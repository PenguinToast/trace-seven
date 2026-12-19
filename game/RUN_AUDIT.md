# Following a run from both seats

November 29, 2026 · Original audit fingerprint `2-53a3747a80f30447`

We set up positions in the engine and played through the animated Chromium table, keeping separate Corp and Runner views open. Each choice updates both tables. We checked the decision, what the waiting player could see, and the resulting cards, payments, damage, counters or run position. We used a desktop and simulated touch in portrait, with a subset in short landscape. These are selected paths through the [card pool](CARD_AUDIT.md). They complement the [multi-step choice walkthroughs](CHOICE_AUDIT.md).

## What players see

- When a card opens a Smart timing window, review the specific ability that caused the pause. Other legal plays are still available. Passing describes the next step, including when you can still jack out. The opponent sees the stage of the run.
- The Corp sees a shortfall when ice costs too much to rez. A pause at a facedown card can be necessary even with nothing to rez. The Corp gets an explanation. Giving the Runner the same waiting message either way helps preserve the bluff.
- Program choices show breaker types alongside the current rezzed ice and its strength. A rapid second tap landing on a breaker as the install picker closes offers a review before spending.
- Secret bids explain the stakes. Once both bids resolve, the match log shows both amounts, even for a pair of zeros.
- Access shows the actual location, progress when known, alternative tools, additional costs and restrictions. The Runner can tell a second copy from the previous access. In Archives a missed steal leaves a private explanation without another confirmation. Public access effects can identify the card to the waiting player. Unrevealed R&D titles stay private.

## When a pause helps

- If the attacked remote loses its last card before success, both players finish the current paid ability window. **Pass priority** lets the other player respond. After two consecutive passes the run ends, neither successful nor unsuccessful. Smart drops any pending approach or jack-out choice. An upgrade in the root or any protecting ice keeps the remote in play. See [CR 4.6.8e](https://rules.nullsignal.games/#rule_remote_server_cease_to_exist) and the [movement checks](tests/engine/movementChoice.test.ts).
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

## Responding while the other seat is choosing

In a room, **Respond** takes priority in the paid window before an action. Either seat can also choose a highlighted ability or legal rez directly. On a combined Smart menu, a response that arrives first counts as the active player passing. Payments, targets and other follow-up choices still get their own prompts.

- **Respond** works even with nothing to play. Passing immediately closes the window. Acting and then passing gives the active player another chance to use a paid ability or spend a click from one menu.
- A facedown agenda and an unrezzed asset look the same to the Runner. Neither adds a confirmation before Stoneship draws. Responding closes free Undo. The players can still agree to rewind.
- The first valid input for that board revision and branch wins. A late response cannot change the previous click or carry into another window. Ignoring the option adds no stop or timer.
- **Pause next** and manual stops preserve first priority. Smart still checks for changes before combining menus. Mirrormorph’s special action, runs, resolutions and closed windows use their usual controls.

See the [engine tests](tests/engine/paidResponses.test.ts) and [room tests](tests/server/paidResponses.test.ts) for the click race, privacy, restart and interruption cases.

## Combining two choices

Smart offers two optional shortcuts alongside the ordinary controls. Each covers one pass. There is no timer.

| Choice | What it covers | What stays open |
| --- | --- | --- |
| **Approach & pass** | The Runner’s first paid pass at the next ice or server, even if the Corp pauses between ice and just passes. Arissana sees the same shortcut with Hush or only events in grip. | The ordinary approach and jack-out choices. A fresh rez lets Arissana install Malandragem and bypass the new ice. |
| **Rez & pass** | A straightforward rez of the approached ice at its displayed price, plus the Corp’s next pass there. | Ordinary rez, separate costs and triggered choices. If the Runner installs, the Corp can respond again. |

The Corp still gets the full window between ice. While the Corp decides, the Runner can use **Pause next** to take back the pending pass privately. A Corp play cancels it. After a plain pass, the same ice, position, server, rez state, legal choices and prices must still match. The shortcut cannot cross a matching approach trigger or pass an encounter.

The [engine checks](tests/engine/approachPass.test.ts) cover real and bluff hands, changed offers and manual timing. The [room checks](tests/server/approachPass.test.ts) cover stale moves, restart, private history, consent to rewind and a late hold. A [separate check](tests/engine/corpIcePriority.test.ts) follows Yagi with a real swap or a bluff. A Corp pass before a rezzed ice covers the same offer at approach. M.I.C. still gets its decision after each break.

## Remaining passes with both shortcuts · December 4, 2026

These counts come from scripted positions and simulated games. A pass-only menu can protect a bluff or confirm a dangerous outcome. The first row shows the effect of keeping a pass. The other rows describe opportunities to explore.

| Position | What happened | What to try |
| --- | --- | --- |
| Six rezzed barriers, a facedown agenda, charged Project Yagi-Uda, Arissana with Hush or only events | Seven Runner passes with ordinary controls, six with the original shortcuts and one with the kept pass. All seven Corp decisions remained with either Hedge Fund or Diviner in HQ. | Try swapping the next ice. Decline to jack out and Arissana can install Hush before the encounter. |
| Add a rezzed Mitra Aman to that remote | Thirteen pass-only Corp prompts, six decisions to decline Mitra and six Runner passes. Declining the trigger brings back the Yagi bluff at each ice. | Preserve the first bluff per ice. Offer **Decline & pass** for a no-effect decline. A real swap, a gain of 3₡ or a Runner install must give the affected seat a fresh decision. |
| Starter HQ behind three Palisades, two Tithes and Diviner. Corp has 0₡ and no alternative funding. | Six Corp passes without a possible rez. The same occurred with three Palisades and three Whitespace in System Gateway. | Skip the generic rez prompt only when the public pool and public funding exclude every rez. Keep independent paid abilities and holds. Standard has Rime and Loot Box. Reverb can discount itself in Startup. |
| Tagged Runner with Self-modifying Code, No Free Lunch and Carmen facing three Lethe and three Phoneutria, all freshly rezzed | Fourteen Runner passes. Initiation and first approach show the same three choices before the first rez. The next twelve follow six reveals and six new tags. | Carry the initial decline through the unchanged pre-rez menu. Keep every fresh install and tag-removal decision. |

### Where the volume comes from

We took either shortcut whenever the selected action offered it. Two samples used legal Open decks from the [game sampler](fuzz.ts). The first ran 2,400 games from seed 721100, favoring a rez and a full break, then passing in paid windows. The second used Medium bots on both sides on the first 400 seeds. Counts describe those policies. They do not estimate human play or guaranteed savings.

- In the first sample, 11,924 Corp turn starts offered only Pass. Of these, 8,087 followed another such start on the preceding Corp turn. In Medium the counts were 1,089 and 474. Consecutive empty menus alone do not establish an unchanged board. A private, cancelable **Pass before my draw until something changes** could expire on new installs, counters, funding thresholds or threats. Show it for both real and bluff opportunities.
- The first sample had 8,322 pass-only Corp ice approaches and 3,518 pass-only Corp server approaches. In 1,719 sequences an empty ice prompt led directly to a Runner continue and another empty Corp prompt. Let the Corp privately mark a specific ice or the server to stop there even for a bluff. A new action, changed route or manual hold would cancel the plan.
- Open servers are a separate movement cost. In Medium, the Runner immediately approached on 4,198 of 4,361 basic runs against a server without ice. The first sample had 13,724 immediate approaches and 2,664 immediate jack-outs on 17,065 such runs. An optional **Run & approach** could take just the unchanged movement choice. Keep ordinary Run, all fees, intervention, and the paid window before success.
- All 6,802 pass-only Runner encounters in the first sample and all 964 in Medium still had unresolved subroutines. Keep the decision and name the consequence, for example **Let Palisade end the run**, when the outcome is certain.

### Preparing a response · December 4, 2026

Both seats can now [prepare one private response](README.md) while waiting in multiplayer. **Respond** still opens the shared window between clicks. **Prepare** leaves the current player’s decision alone. It never adds a timer or a confirmation for the opponent.

- Before a jack-out decision, the Corp can quote the next ice, the inward window before faceup ice or the server. A matching approach trigger prevents quoting through it. A real inward play interrupts **Approach & pass**, even when the Runner’s legal installs still look identical. An inward pass keeps the shortcut.
- At an open paid window, either seat can prepare a legal paid ability, rez, pass or **Ask me** for its next priority. If another pass would end the window, the waiting seat can ask only on a play or on the rez of the approached ice. A request survives a cost or target prompt. The Corp can rez a different card first without satisfying **Ask on rez**.
- The engine uses the [same offers](engine/actions.ts) as ordinary priority. The [one-shot instruction](engine/preparedResponse.ts) checks the copy, mode, price, targets, server, position and ice state. An intervening play disarms automatic spending. A new stop can stand in for a bluff, including in the opponent’s Undo state. The menu omits scoring, automatic breaker combinations and a Runner pass that would let unresolved subroutines fire.

### Further ideas for Respond

- **Choose a destination.** Let the Corp tap an ice to stop there or choose **Pass to server** for an unchanged stretch of rezzed ice. Keep the final server decision. For an open server, pair the Runner’s **Run & approach** with the Corp’s private **Pass here once**. In Medium, 1,765 basic runs went straight to an open server and a Corp prompt. The Corp passed 1,660 times, rezzed 92 times and used an ability 13 times. A preselected pass could save the handoff. A preselected rez mainly saves waiting.
- **Put the likely response on the table.** Keep generic **Respond** for a bluff and offer a named action like **Draw 2 · Stoneship** beside it. Of 7,795 nonempty Runner response menus across both samples, 7,422 had one option and 2,342 offered only pumps. Keep situational pumps on the card. Of 29,039 nonempty Corp menus, 26,017 offered only rezzes. Show the price on the card. These are optional actions, not mandatory stops.
- **Let a card remember one decline.** On Mitra Aman, try **Decline & pass** at the current ice or **Ask at this ice** on a chosen later ice. A useful ability could declare the public events that reset a decline. Preserve unrelated plays and the option to bluff.
- **Prepare for the next turn.** Offer **Start if unchanged**, **Rez Nico** or **Ask before draw** while the Runner finishes. Of 2,344 immediate Runner end-turn to Corp start-window handoffs in Medium, 802 were pass-only, 169 led to rezzes and nine led to scores. A newly possible score, change of funding or fresh trigger must interrupt a pass.

Keep preparations cancellable and available for a bluff. Honor the active player’s first opportunity. Recheck the destination, card copy, mode, price and targets. A reveal, redirect, intervening play or hold returns control to the players. Never wait for a preparation, reopen a closed window or execute a stale request on a later turn.

### Timing controls in other clients

In a [J.NRO solo game](https://j.nro.run/tutorials), the end of the Corp action phase offered three destinations through the beginning of the Runner turn. An open Archives run offered **Approach Server** from initiation. Against facedown ice on HQ, **Pass Ice** stopped on the bot’s Diviner rez and offered **Encounter Ice**. The settings separate full control, action shortcuts, routine pre-action passes and a Corp pass before jack-out.

Jinteki offers [Corp auto-pass for the run](https://github.com/mtgred/netrunner/blob/d655aefb67e072cc83e60f2062bf1519c216218d/src/clj/game/core/runs.clj#L185-L203) through rezzed ice and intermediate movement. It leaves the last movement window and nested encounters alone. Its [turn code](https://github.com/mtgred/netrunner/blob/d655aefb67e072cc83e60f2062bf1519c216218d/src/clj/game/core/turns.clj#L114-L142) distinguishes an active player’s own stop from a requested two-player stop. [Optional abilities](https://github.com/mtgred/netrunner/blob/d655aefb67e072cc83e60f2062bf1519c216218d/src/clj/game/core/optional.clj#L72-L95) can expose card-specific yes, no and ask preferences. For our table, a visible, one-run choice with an explicit destination would limit accidental carryover.

## Animation and interaction follow-up

[Follow-up checks](CHECKS.md) used rules fingerprint `2-db144506770eb7c0`.

- Tether names the action on the rig card and briefly connects it to the ice. It leaves out the trail when either endpoint is offscreen. A matching breaker type is a guide. Strength, costs and special restrictions still matter.
- Echo keeps the access scan and moves the previous card into a private result for the next access in the same breach. Route adds the destination and pool balance after a known payment. Hosted or temporary credits can make that balance uncertain. A crowded short landscape panel offers **Read** to show the rules.
- Duet reveals both secret bids with the outcome. On Konjin, the next choice itself explains the extra encounter. ZATO still declares the subroutine before the opportunity to interrupt and the decision to trash the ice. Urtica Cipher and Phật Gioan Baotixita show the counter bonus and any adjustment to damage in the damage cue and match log.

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

Open **Match log** to review the full list of cards in a recent private reveal from the seat that saw it. These checks don't measure player comprehension, cover every combination or simulate network latency.
