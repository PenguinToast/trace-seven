# Following a run from both seats

November 29, 2026 · Original audit fingerprint `2-53a3747a80f30447`

We set up positions in the engine and played through the animated Chromium table, keeping separate Corp and Runner views open. Each choice updates both tables. We checked the decision, what the waiting player could see, and the resulting cards, payments, damage, counters or run position. We used a desktop and simulated touch in portrait, with a subset in short landscape. These are selected paths through the [card pool](CARD_AUDIT.md). They complement the [multi-step choice walkthroughs](CHOICE_AUDIT.md).

## What players see

- When a card opens a Smart timing window, review the specific ability that caused the pause. Other legal plays are still available. Passing describes the next step, including when you can still jack out. The opponent sees the stage of the run.
- The Corp sees a shortfall when ice costs too much to rez. A pause at a facedown card can be necessary even with nothing to rez. The Corp gets an explanation. Giving the Runner the same waiting message either way helps preserve the bluff.
- Program choices show breaker types alongside the current rezzed ice and its strength. A rapid second tap landing on a breaker as the install picker closes offers a review before spending.
- Secret bids explain the stakes. Once both bids resolve, Recent changes shows both amounts, even for a pair of zeros.
- Access shows the actual location, progress when known, alternative tools, additional costs and restrictions. The Runner can tell a second copy from the previous access. In Archives a missed steal leaves a private explanation without another confirmation. Public access effects can identify the card to the waiting player. Unrevealed R&D titles stay private.

## When a pause helps

- The final paid window covers possible destinations before Maintenance Access or Baker redirects. It also covers roots exposed by Pinhole Threading, an alternate R&D breach or Virtuoso’s later HQ breach. The Corp decides before learning which way the Runner will go.
- In the full pool, an unrevealed remote root can get one early bluff against already rezzed ice. This lets Mitra Aman act before approach and ZATO City Grid act before encounter. A pass covers the same rez options until someone acts or the ice changes. A facedown ice can represent Rime at a public breaker strength threshold.
- Smart still offers specialty rezzes outside those shared windows. An off-site Magistrate Revontulet can cause a pause before HQ even when the server is open. Prompting for every unrelated facedown card would interrupt many runs, so a pause here can still give a timing clue.
- To represent Magistrate with a facedown agenda elsewhere, choose **Pause next** while the Runner decides whether to jack out, or set **Before approaching server** to **Always**. The Runner sees the same pause and Undo availability as for a real Magistrate. A public pause, such as the one for an unrevealed upgrade in HQ itself, still allows free undo if nothing else was disclosed.
- Smart pauses before unbroken subroutines, even with an empty rig. Unity’s strength boost cannot break a barrier. The Runner can review Leech or Self-modifying Code without paying and see the break options change after using the ability.
- A forced zero in a trace or psi game still shows the stakes. An unaffordable Manegarm Skunkworks shows the missing toll before the run ends. ZATO names the subroutine before AirbladeX can interrupt it.
- Curupira needs a barrier and 3 power counters. Malandragem’s counter ability needs strength 3 or lower and its once-per-turn use. Its Threat 4 ability is a separate option. Check again if Chisel lowers the strength, and stop the encounter if it trashes the ice.
- Aircheck and Trick Shot can offer another run after a payout makes a remote affordable. When only one remote qualifies, the button names it. Payment remains a separate choice.
- Archives offers the root, relevant printed access effects, possible steals and cards affected by other abilities. The discard pile stays available while other accesses resolve. An effect can change the price of a steal, return a card to HQ or add a new facedown card. Accessing Mavirus before trashing the root can protect Audrey’s next virus. Charm Offensive can see a matching title before The Basalt Spire recovers it. Hosting instead of accessing with Heliamphora does not count as an access.

See [encounters](tests/engine/encounterOrder.test.ts), [Archives](tests/engine/archivesOrder.test.ts), [trigger conditions](tests/engine/conditionOrder.test.ts) and [follow-up runs](tests/engine/runTargets.test.ts).

## Fewer clicks during priority · design experiments

Only the [cross-turn Smart pass](README.md#controls-and-timing) is implemented. The following shortcuts were explored with local simulations. They are proposals for the table.

### Responding while the other seat is choosing

In a room, private timing changes wait for the current player’s next move. Pressing **Pause next** while the Corp considers a credit click can therefore give the Runner a window *after* that click. The engine can also separate the still-open paid window from the action menu before the click is spent.

Give the waiting seat an explicit **Respond now** action while the shared window is open. Tapping Stoneship’s draw ability could request the window and use it in one gesture if the Corp has no intervening decision. Keep the general request available even with no play, so the other seat cannot infer a particular card. Keep **Pause next** private.

- Give the active player first priority. If they can act, show the request without the card name. Discard the shortcut if they act or another decision intervenes. Ask the Runner what to do when priority returns.
- Accept the first input for that board revision and branch. A stale click must refresh. Never spend a card retroactively or hold a request for a later window. The request itself is public and closes free undo. No countdown or mandatory wait.
- Limit it to a combined action menu with an open paid window. Exclude special actions such as Mirrormorph, closed windows, runs and resolutions. Keep an explicit request scoped to this window so a nested window cannot consume it.

An in-memory prototype with a simulated revision check drew two cards at three Corp clicks. With the credit click first, the Runner kept Stoneship and the Corp had two clicks. A Corp rez preserved first priority and canceled the automatic draw. A request followed by a pass could not reopen the closed window. All four histories replayed. The experiment used existing engine controls and did not test network concurrency.

### Combining two choices

Keep the ordinary action and offer a deliberate shortcut alongside it. In 69 medium-bot games, 437 of 802 basic runs and 332 of 340 quick breaks led directly to a decision to continue. A further 166 decisions to approach led immediately to an Arissana pass. There were 47 immediate passes after a rez. These are opportunities seen in bot play, before safety checks.

| Proposed choice | What the second step can cover | When to ask again |
| --- | --- | --- |
| **Run HQ & approach** or **Break all & continue** | Only the next jack-out decision on the same path. | An intervening choice, paid effect, redirect, new information or changed ice. |
| **Approach & pass** | The Runner’s initial paid pass before approaching that server. Offer the same choices with or without a legal Arissana install. | The Corp acts and priority returns to the Runner. |
| **Rez & pass** | The Corp’s next pass in this same window. | A reveal, a draw such as Spin Doctor’s, an unexpected payment or an intervening ability. |

In a local prototype, an open HQ run continued and a protected one stopped for ice. Nico Campaign passed after rez, while Spin Doctor kept its next decision. All four histories replayed. Use the existing [two-step command pattern](server/commands.ts) to validate and record each move separately. Never send the second command blindly or queue it across another player’s decision.

## Animation and interaction follow-up

[Follow-up checks](CHECKS.md) used rules fingerprint `2-db144506770eb7c0`.

- Tether names the action on the rig card and briefly connects it to the ice. It leaves out the trail when either endpoint is offscreen. A matching breaker type is a guide. Strength, costs and special restrictions still matter.
- Echo keeps the access scan and moves the previous card into a private result for the next access in the same breach. Route adds the destination and pool balance after a known payment. Hosted or temporary credits can make that balance uncertain. A crowded short landscape panel offers **Read** to show the rules.
- Duet reveals both secret bids with the outcome. On Konjin, the next choice itself explains the extra encounter. ZATO still declares the subroutine before the opportunity to interrupt and the decision to trash the ice. Urtica Cipher and Phật Gioan Baotixita show the counter bonus and any adjustment to damage in the damage cue and Recent changes.

The updated walks check the actual payments, the Runner’s view of consecutive copies, and both an equal pair of zero bids and an unequal pair on Adrian Seis. The engine check compares the entire Runner and public views for different secret Corp bids. See [test results](CHECKS.md).

## Paths played

| Situation | Cards and outcomes checked |
| --- | --- |
| Timing and passing | Flip Switch and No Free Lunch remove a tag before B-1001. Pass instead and lose the run. Spin Doctor shuffles away a target before an Archives breach. The Red Room ends a run from another server. Stoneship Chart Room draws before access. Tread Lightly raises Palisade’s rez cost. |
| Mid-run installs | Simulchip, Buffer Drive, Saci, Self-modifying Code, Arissana Rocha Nahu: Street Artist, Gauss, Botulus, Window of Opportunity and Jeitinho. Check which card opened the window, what was trashed, where a program went and whether it stays installed. |
| Altering an encounter | “Baklan” Bochkin, Arruaceiras Crew, Pelangi, Malandragem, Capybara, Physarum Entangler, Afterimage, Laser Pointer, Fransofia Ward, Backstitching, Curupira, Alarm Clock, Cordyceps and Spree. Follow weakening, changing a subtype, spending the last counter, bypassing, swapping and moving a hosted card. |
| Continuing or changing runs | Always Have a Backup Plan, S-Dobrado, Baker, Maintenance Access, Mu Safecracker, Trick Shot, Aircheck and Beta Build. Follow a retry, redirection, extra accesses and a second run. |
| Corp responses | ZATO City Grid, Nanisivik Grid, Brasília Government Grid, Tributary, Tatu-Bola and M.I.C. Resolve a chosen subroutine, turn over ice in Archives, derez or swap ice, and spend a click after a full break. Pay or decline the tolls on Cayambe Grid and Manegarm Skunkworks. |
| Secret bids | Adrian Seis, Letheia Nisei, Konjin, Hyoubu Precog Manifold and See How They Run. Check matching and different bids, access limits, a second encounter, a successful run ending before access, tags and core damage. |
| Breach and private information | Stargate, The Twinning, Conduit, Jailbreak, Prognostic Q-Loop, Cataloguer, Chrysopoeian Skimming and Blueberry!™ Diesel. Check private peeks, replacements, extra cards and repeated breaches. |
| Access effects | Ganked!, Mr. Hendrik, Mavirus, Angelique Garza Correa and Urtica Cipher. Follow forced encounters, purging, lost clicks and damage through the next decision. |
| Costs and restrictions | Bellona, SDS Drone Deployment, Méliès City Luxury Line, Offworld Office and Nico Campaign. Pay, decline, or lack credits, clicks or a program. Check Daniela Jorge Inácio’s extra grip cost, Ansel 1.0’s prohibition, Mahkota Langit Grid with Demolisher after trashing the grid, Perfect Recall across copies, and Pinhole Threading across servers. |
| Alternate access tools | Cupellation hosts an asset, Gourmand trashes and draws, a second Lampades spends stealth, Eye for an Eye trashes a grip card, and Carnivore trashes two. Continue the breach and verify which copy was stolen or left behind. |

## Repeatable checks

Use the [Chromium setup](CARD_AUDIT.md) from this directory. Finish the build before running the server tests, which compare the shell with exact bundle hashes.

```sh
npm run build
npm run check
npm test
node --experimental-strip-types tests/audit/runSequences.mjs
node --experimental-strip-types tests/audit/browser.mjs --sequences
node --experimental-strip-types tests/audit/interactionRoutes.mjs 1200 1
WINDOWS=1 MANUAL=1 node --experimental-strip-types tests/audit/interactionRoutes.mjs 120 4001
```

The [two-seat sequences](tests/audit/runSequences.mjs) repeat Simulchip into Saci before rez, a Self-modifying Code install during an encounter, a Gourmand trash followed by two costly Bellonas, and both Adrian Seis outcomes. They run at 1440 × 900, 390 × 844 and 568 × 320. The remaining browser paths above were exploratory. [Timing](tests/ui/prioritySteps.test.ts) and [access](tests/engine/decisionMetadata.test.ts) regressions also check the private data sent to each seat.

Long private reveals can still be abbreviated in compact Recent changes. Expand them for the complete text. These checks don't measure player comprehension, cover every combination or simulate network latency.
