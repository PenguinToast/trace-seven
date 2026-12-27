# Test reports through build 268

These reports preserve the commands and links used at the time. The [last checkout with the TypeScript engine](https://github.com/PenguinToast/trace-seven/tree/fc21b43f7dd4515520576bd8429675fe9530f58b/game) includes the retired engine and its test suites.

[Current commands and responsive matrix](CHECKS.md) · [Earlier reports](CHECKS-archive.md)

This section of the original test log ends with [build 268](https://github.com/PenguinToast/trace-seven/tree/f62e3665bed6cf7eb3da144effcc038eeb5ebdc0). The results describe the versions and test conditions at the time. See the current guides for supported commands and coverage requirements.

## Explicit card references and reasons for blocked actions · December 19, 2026

- `npm run check` now requires [classified text slots](tests/checkInterface.ts) and [classified disabled states](tests/checkDisabled.ts). This supersedes the two manual checks in the previous audit. The [regression cases](tests/ui/interfaceSlots.test.ts) include renamed translators, computed keys, forwarded arguments, a forged card message, a cast to a protected type, unexplained booleans, prop spreads, bare ARIA commands, and missing, generic or untranslated reasons. A deck whose name matches a printing keeps its literal name beside the translated card.
- Checked representative states across all 80 [responsive configurations](CHECKS.md#responsive-ui-checks) and all 13 languages in Chromium and WebKit. Covered board jumps, identity timing and inspection, disabled choices, reorder limits, deck controls, profiles, replay privacy and expiry, offline file import, alerts, and duplicate readiness requests. Checked the server and puzzle setup limits, including re-enabling after removing an item. Separate English input runs exercised hover, keyboard, emulated touch and dismissal. A blocked action could explain itself without submitting a command.
- Covered campaign receipts, Heist gear and restrictions, puzzle timing and move logs, and both outcomes of the agenda lesson. Compared 60,060 Heist goal outputs across languages before and after introducing card slots. All matched. The lesson kept the same emphasis, with a French article corrected. Five coaching and hosted-card states passed across 92 layout and hand combinations in every language, including cases where a hidden card must remain unnamed.
- These checks enforce the declared text role or reason. They cannot prove that a caller correctly describes a wait or a visible limit, or that arbitrary data declared as player input really came from a player. Authored lesson prose and old replay captions retain their dedicated readers. Browser runs used isolated states and simulated account and notification data. Physical devices, screen readers and exhaustive match play were outside the sweep.
- All 3,344 tests passed with four workers. Repeated 106 focused tests after the compatibility and wording changes, then the four authoring cases after tightening the cast check. The final type, decision, saved position, release history and production build checks passed. The language check covered 2,549 gameplay keys and 4,476 interface and error messages in all 12 translated packs. Port 4310 served the exact JavaScript and CSS at the built content hashes after restart.

## Card names, disabled actions and repeated labels · December 19, 2026

- Exercised representative states across all 80 [responsive configurations](CHECKS.md#responsive-ui-checks) in English and the 12 translated languages. Checked host selection, first and later effect choices, two breakers with separate boost and break prices, deck limits, identity inspection and deck loading. Rechecked narrow windows after German and Russian deck controls overflowed at 320px.
- Checked profile totals and missing data, replay expiry and file selection, automatic sharing, viewer consent, readiness and offline recovery. Checked Receipt progress, Heist loot and deck restrictions, all 12 Runner names, both puzzle timing editors and both sample puzzles. Changing language before creating a sample updated its card names. Editing the example preserved the author's text.
- Repeated six live and recorded decisions in all languages across 92 browser, layout and preferred-hand combinations. Checked the name, reachable choices and dispatched action. In separate English pointer runs across the 80 profiles, checked hover or tap, opening and dismissing explanations, and that blocked actions never submitted. Checked keyboard focus and Escape on desktop.
- The language check rejected deliberately inserted literal titles, a nickname, a constant, a choice between two names, a shorthand argument and a Japanese translation containing an English title. It checks known printings and aliases in authored messages and translated interface labels. It cannot infer the meaning of arbitrary computed strings. The replay tests check exact historical templates and preserve literal arguments in every language.
- For a blocked command use [DisabledButton](ui/DisabledButton.tsx), or [UnavailableButton](ui/cards/Unavailable.tsx) for a card ability. These controls explain the restriction without a command or shortcut. The regular checks rejected a hand-built display-only disabled button and a custom `aria-disabled` command. Native conditional disabling remains available for pending requests and visible limits. Review new conditions to decide whether they need an explanation. Tested unavailable subroutines before and after selection in both browsers at 390×844, 568×320 and 1280×720 in all languages.
- Browser runs used isolated game states and in-memory drafts. Physical devices, screen readers, external notifications and every possible match or campaign branch were outside the sweep.
- The type, language, decision, release history and production build checks passed. All 3,340 tests passed with six concurrent workers. One earlier parallel run missed a database wait sample in the telemetry test. The restarted local server returned the exact built JavaScript and CSS at their content hashes.

## Scrolling through the board log · December 19, 2026

- On the saved Arissana vs. MirrorMorph final board, Chromium and WebKit reached all 580 captions from an initial 32, back to the opening hands. All 474 grouped rows matched the full log in order. Only one additional archive request was needed.
- On disposable copies of the game, checked the first 212 captions, a live move while reading, the new update count, **Latest**, card inspection, expandable details, search in the full log and the final board. Tested a slow or failed initial load, **Retry**, socket interruption, reconnect and rewind. The first visible caption stayed available when a new move arrived before history loaded. A stale failure after rewind was ignored.
- Checked all 80 [responsive configurations](CHECKS.md#responsive-ui-checks), including short landscape phones and every Duo layout, with a second pass after changing how the board locates the visible row. In these positions, 25 layouts had enough space for the board feed in at least one state. All 80 opened and searched the full log. Checked rotation, both hand preferences, desktop wheel, taps and a simulated Chromium swipe. Repeated scrolls used the scroll position directly. After adjusting how a retry restores the reading position, repeated the saved match and failure checks in both browsers. Physical devices and screen readers were untested.
- The 49 focused log, playback, rewind and archive tests passed with gameplay auditing. The production build, types, release history and all 12 language packs passed. The restarted server on port 4310 served the matching engine, browser, manifest and assets.

## Skirmish table title · December 19, 2026

- Verified the player-facing title in a saved Arissana vs. MirrorMorph Skirmish with the old Practice title. The table and replay use the mode and difficulty. New games and rematches save the corrected title. No existing records were rewritten.
- The 13 solo integration tests, production build, release history and language checks passed. A disposable database check covered all four levels, a rematch of an older game and unchanged titles for other modes. The restarted local server served the matching engine, manifest, browser and bundles.
- All 80 [responsive configurations](CHECKS.md#responsive-ui-checks) passed in Chromium and WebKit. Checked History, the result, replay and return, rematch, the desktop heading and the compact match menu. Used English and German, touch, mouse and keyboard, and rotated with the menu open. Physical devices and screen readers were untested.

## Point changes and kept turn-start passes · December 19, 2026

- All 94 focused timing, replay and integration tests passed with gameplay auditing. The production build, types, translations and release history passed. The read-only save check found 23 unchanged games, 58 eligible for a menu refresh and none blocked. After restart, port 4310 matched the built engine, browser, manifest, JavaScript and CSS.
- In a saved Arissana vs. MirrorMorph game the Runner stole four agendas worth 10 points. Both Nightmare Archive penalties appeared at their own playback moves, 252 and 418, for an 8–5 finish. The Corp scored three agendas. Comparing the recorded opportunities and opt-ins in memory, 28 of 35 explicit Runner turn-start passes matched the new rule. Keeping each fresh offer would cover 29, compared with zero under the previous rule. This comparison used stored positions and did not simulate a different match.
- Checked the credit timeline in all 80 [responsive configurations](CHECKS.md#responsive-ui-checks). Verified all nine flag destinations, signed values and agenda counts. Opened card details, replayed a penalty and returned to the selected flag. A modified recording put a winning steal, a forfeit and a bonus without a card on the same move. Checked individual selection, Shift and arrow navigation, zoom, rotation and replay. Both engines played all nine moves on desktop and two German phone layouts. Seven WebKit cases passed on retry after waiting for History to finish loading.
- Exercised both seats in the local table across the same 80 configurations, including short landscape phones, every Duo size, both hand preferences, touch, pointer and keyboard. Checked saving and cancelling each pass, a draw, Pause next and resumption, a new unrezzed card, Timing, the full log and a turn-start card question. Repeated the sweep with new heap and rig programs, an unchanged Simulchip cost and the updated help. Live two-seat checks used disposable rooms at 660 × 659 in Chromium and 594 × 368 in WebKit.
- At 1180 × 820 the German cancel label and icon extended less than a pixel beyond the button border without clipping. At 600 × 600 the last German action can require a short scroll. The sweeps used emulated browsers and sampled English and German. Physical devices and screen readers were untested.

## Losing the attacked remote · December 19, 2026

- All 3,324 tests passed with gameplay auditing. The [movement regression](tests/engine/movementChoice.test.ts) covers both queued choices and a reload during Spin Doctor’s Archives choice. Checked 384 combinations of timing settings, rez timing, Archives contents, paid abilities and save restoration. Priority stayed in the original window. Six controls with an upgrade or unrezzed ice left in place reached the server and breached it.
- Exercised both seats in the bundled table across all 80 [responsive configurations](CHECKS.md#responsive-ui-checks), including short landscape phones and every iPhone Duo layout. Removed Spin Doctor at initiation, during movement and before approach. Checked interrupted movement, both passes, the waiting messages, Self-modifying Code and return to the action menu. Rotated during priority and tried both hand preferences. Chromium at 660 × 660 passed on retry after waiting for the command to arrive.
- Checked labels and accessible descriptions in all 12 translations across 23 layouts. In Russian on WebKit at 600 × 600 with Self-modifying Code available, scroll the decision panel to reach **Pass priority**. The phase stays visible above the board. The harness selected Archives cards and the program directly in the engine. Physical devices, screen readers and live multiplayer were outside this browser check.
- Types, save contracts, translations, release history and the production build passed. After restart, port 4310 served the matching version, manifest, JavaScript and CSS.

## Bot choices and Smart timing · December 18, 2026

- Played 24 pairs of seeded games with Hard on both seats. In one copy, toggled a stop twice before each sampled action or a hold twice before each sampled bid. All 6,044 chosen plays, 3,244 samples and 24 winners matched across 6,488 extra inputs. The [action test](tests/ai/variation.test.ts) also checked actual passes in separate priority windows and rejected stale menu keys. The [bid test](tests/ai/psi.test.ts) compared repeated contests, manual payments, cold reloads and the next action.
- All 3,320 tests passed with gameplay auditing. The [match audit](tests/audit/logGames.ts) covered 176 games, two targeted decisions and 177,700 board projections. The historical board comparison omits Diviner’s newer condition label when checking the original release 183 hashes. Current boards are still compared in full.
- Read-only recovery found 23 unchanged local positions, 56 eligible for a menu refresh and none blocked. The type check, save contracts, 12 language packs, release history and production build passed. After restart, port 4310 served the matching engine version, JavaScript, CSS and manifest.

## Payments and dependent effects · December 18, 2026

- The [match audit](tests/audit/logGames.ts) checked 45,470 decisions from 176 games and two targeted decisions, with 174 decks and four perspectives. It verified 181,880 board projections, 239,032 details and 549 breaks. All 31 event types, ten board detail types and five resource types appeared.
- Tested repeated and split payments, two separate charges from one instruction, a bank emptied and trashed during payment, nested plays, hidden fees, clipped parents and suspended choices. Changed or removed captions when checking replay, feedback and rewards. Cold recovery caught an object shared between a breach and its granting play. Capturing the action by value preserved the same key at all 393 decisions of the failing game.
- All 3,313 tests passed across runs. One bug report in the full run compared different checkout versions during an edit. The unchanged test passed with 199 others on the final engine. An extra run began before generated assets were available in a temporary copy. File serving there rejected symbolic links, and some account tests timed out under load. The UI bundled in isolation. Concurrent changes elsewhere in the shared checkout advanced its engine version during the local build. All 84 frozen recovery checks passed against the original expected outcomes. Read-only preflight found 24 unchanged local positions, 55 eligible for menu refresh and none blocked. The build, save contracts, translations and release history passed. Port 4310 returned the built JavaScript, CSS and manifest byte for byte.
- Both seats passed Deep Dive’s two steals and win, Orbital Superiority’s tag, damage and flatline, and Skip and Escape across 80 background Chromium and WebKit configurations. Languages rotated by size. Retried three Chromium timing failures at 660×660, 568×320 and 932×430. All passed on retry.
- With captions removed, checked paid boosts, breaks, repeated HQ steals and one hosted arrival per card across the 80 configurations and 12 extra left-handed square runs. Included short landscape, every Duo layout, rotation during access and duplicate snapshots. Offscreen flights can be skipped. Later refinements to standalone payments and firing instructions were checked in automated tests. The browser sweep used a local board harness and covered representative plays. Physical devices, screen readers, listening and every language at every size were outside the sweep.

## Independent event history · December 18, 2026

All 3,308 tests passed with gameplay auditing and three workers. An earlier run crossed a minute boundary between two lobby timestamps in the private spectator test. The full rerun passed with that test unchanged.

- The [match audit](tests/audit/logGames.ts) checked 176 games with 174 decks, 45,635 decisions and 182,540 projections. Each of the four viewers received all events from the current move and an unchanged suffix of earlier events. Covered all 30 event types. The [window tests](tests/engine/eventWindow.test.ts) also checked caption churn, a silent batch of 64, missed frames, rewinds and private R&D accesses.
- All 84 frozen recovery checks passed. The historical comparisons reconstruct the original caption-sized windows in the test harness. Expected outcomes and saved fixtures are unchanged. Read-only preflight found 24 unchanged local positions, 55 eligible for a menu refresh and none blocked. The production build, types, save contracts, 12 language packs and release history passed. The restarted local server returned the exact built manifest, JavaScript and CSS.
- In 80 background Chromium and WebKit configurations, both seats passed Deep Dive’s two steals and win, Orbital Superiority’s tag, damage and flatline, and Skip and Escape. English and translations rotated across layouts. The sampled effects and controls fit, including on short landscape phones and every Duo layout.
- Checked an ice break and consecutive HQ accesses to identical agendas in all 80 configurations. Another 30 runs removed captions and zeroed caption positions, including safe areas, both square layouts and rotation during access. A repeated snapshot scheduled just one hosted Hush arrival in all 80. The illustrated flight appeared in 33, with offscreen motion eligible to be skipped. These checks used a local board harness. Physical devices, audible playback and screen readers were outside the pass.

## Independent action history · December 18, 2026

- All 3,300 tests passed with gameplay auditing and two workers. The production build, types, save schemas, release history and 12 language packs passed. After restart, port 4310 served the built manifest and byte-identical JavaScript and CSS.
- The [match audit](tests/audit/logGames.ts) checked 176 games, 174 decks, 43,945 decisions and 175,780 projections. Two explicit decisions covered a subtype change and a private stack look. The audit checked all 30 event types, excluding private looks from the public spectator view.
- Verified the original action and copy through repeated plays, self-trash, a return to hand, nested operations, prevention, separate accesses, replacement subroutines and lasting strength changes. Changed or removed captions in reward, result, pile and AI tests. The frozen inputs and prior outcome hashes remain unchanged.
- Reopened eight decisions from two earlier Deep Dive save formats. Missing evidence of a first steal left the reward locked. The read-only local save preflight found 20 unchanged games, 55 with refreshed menus and none blocked, matching the prior build.
- Both seats passed a winning second steal and Skip in 80 background Chromium and WebKit emulations, including every Duo size, short landscape phones and six square sizes. Four further samples covered Orbital damage and flatline. Checked the animation and controls across the supported languages with no clipping at the sampled frames. The isolated board used the layout from before the separate foldable redesign. Physical devices and screen readers were outside this pass.

## Outcome attribution · December 18, 2026

- All 3,289 tests passed with gameplay auditing. Rechecked the updated Heist, puzzle, achievement, run and result assertions under the same audit. The production build, types, generated save contracts, translations and release history passed. Port 4310 served the matching manifest, JavaScript and CSS.
- The [full-match audit](tests/audit/logGames.ts) checked 176 games, 174 decks and 43,945 decisions across four perspectives. It verified each play reference against that viewer’s earlier plays, even after the source scrolled out of the live log. All 75 local save and rewind positions passed read-only preflight. Of these, 55 would refresh their pending choices.
- Restored an operation during damage prevention, three Winchester bids, a paid effect blocking run success and two delayed plays of one copy. Checked hidden sources, a score-area addition, changes to points and the goal, and a failed draw after sabotage. An interrupted hit from an older save retained its original print-only cause.
- On the live table, both seats passed a winning second steal and Skip across all [68 emulations](CHECKS.md#responsive-ui-checks), with English and the 12 translations distributed across sizes. Checked an Orbital Superiority hit and flatline at 390×844 and 669×867 in Chromium and 568×320 and 1440×900 in WebKit. No clipping in the sampled frames. This internal change had no layout edits. The browser pass omitted replay, reduced motion, rotation, physical devices and screen readers.

## Action links on agenda steals · December 18, 2026

- All 3,282 tests passed with gameplay auditing and three workers. The production build, language and release history checks passed. The restarted local server returned the built JavaScript and CSS byte for byte.
- Verified the granting card and play in each viewer's log for Jailbreak multiaccess, separate plays of the same Khusyuk copy, a Virtuoso follow-up breach and a basic run. Checked that private accesses leave no gaps in the other seats' play numbers. Resumed a nested Sudden Commandment and Mitosis install and validated the links without revealing the facedown card.
- Resumed four positions from `d2367a5a`, before each choice of card and each steal on one Deep Dive. All four earned Double dip. A missing earlier play or first-steal record withheld the award. Tested rewinds before and between steals with PostgreSQL.
- Checked a winning second steal and Skip from both seats on all [68 emulated layouts](CHECKS.md#responsive-ui-checks), rotating languages. At 390×844 in Chromium, also tested a resumed older match, the completed older recording, forward playback and silent direct entry. The visual design and timings are unchanged. Physical devices and screen readers were outside this check.

## Damage and sabotage · December 18, 2026

- Used both seats’ engine views on the production table. Across all [68 emulations](CHECKS.md#responsive-ui-checks), checked one and three net, meat, HQ and R&D losses live, in forward replay and with reduced motion. Checked mixed damage, core damage, ordinary trash, split sabotage and seeking in portrait, short landscape and desktop. All 3,552 updates passed. A hidden HQ fan had one strike. The Runner never saw private R&D faces. The Corp saw the public Grip recap. All 573 sampled anonymous damage fans fit inside the mat and below the damage label at the cut. Measured the nominal spread, excluding decorative overflow. In four 568×320 cases with an ordinary installed card outside the mat, the Heap badge appeared without a flight.
- Rechecked 812 updates across the matrix with the revised lift, including paired samples on six profiles and equipped Orbital Superiority hits. The moving clip matched the previous visible bounds within 0.063 CSS px at 854 sampled positions. Reduced motion and seeking showed no moving cuts. Escape, resize and rewind cleared the flights. The samples exclude an interrupted carry with a nonrectangular mask, physical phones, screen readers and a live network connection.
- Alternated the original slash, distinct cut with the old hand crop, moving boundaries and the separate shockwave finish in background GPU Chrome. In four repeated triple meat hits per viewport, median paint events during the cut fell from 67 to 2 in portrait and from 72 to 8 on desktop. Median renderer CPU time in that window fell from 69.7 to 55.8 ms and from 68.5 to 57.9 ms. Keeping the shockwave transparent for 33 ms on the flight clock removed five late intervals in portrait relative to the moving clips alone. Neither version with moving clips had late intervals on desktop. Rechecked both seats live and in forward replay at all 68 layouts on the final build. All 272 updates passed. All 406 waves ended at the same visible time and stayed transparent through the added interval.
- Profiled six decisions with engine-generated views at Steady in headless Chrome 149 with Metal on an M3 Max at 1440×900 and 390×844 touch, both DPR 2. Compared the prior slash and final production UI on first use and two more matches in the same tab. During repeated cuts Chrome reported no partial or dropped frames, down from 10 partial and zero dropped. Active delivery intervals over 16.7 ms went from 1/1,626 to 2/1,686. Both remaining gaps were in the three-card Runner hit (25 ms on phone and 33.3 ms on desktop), with no renderer main task above 1.3 ms nearby. The separate shockwave finish did not eliminate every late interval. First-use cuts went from 3/782 late to 0/835. Chrome accepted all 198 effect sprites, 168 edges, 192 halves, 192 trails and 108 moving hand clips for compositing.
- Across the whole repeated decisions, including the board update and cleanup, intervals over 16.7 ms went from 13/7,086 to 23/6,900, partial frames from 36 to 22 and dropped frames from zero to nine. All nine drops occurred in the first 140 ms of one portrait update before the three-card Corp cut. First-use decisions went from 11/3,504 late to 10/3,410. The cut and landing windows are estimates from the flight clock. The final sweep ran after the original sweep with varying host load. The 60 fps comparisons were sampled separately on the production table.
- Retested the three-card Corp hit in portrait five times per build. The 58.3 ms setup gap did not recur. Two of four warmed updates on the new build had a 25 ms setup gap and none did on the original build. All ten cuts met the 16.7 ms target. Passed 98 focused tests, release history validation, the type and language checks and the production build. Verified the local HTML, script and styles on port 4310. The full test suite was not run for this change.

## Deep Dive and Orbital Superiority · December 18, 2026

- All 3,279 tests passed with three concurrent workers, including the original frozen Deep Dive positions. The production build, type and language checks and append-only release history passed. Verified the local server's JavaScript and CSS byte for byte after restart.
- Passed the English Achievements, Personalize and room walkthroughs on all 68 layouts. Tried the native selector, replay, interruption, reduced motion, focus, Save, Cancel, the unsaved changes prompt, reset and persistence. Repeated 812×320 and 720×540 in Chromium after a pause for profiling expired their timers. Short landscape panes can require scrolling to read the challenge. Automated selection did not check the OS menu on a phone.
- Exercised all five equipped outcomes on both seats in matches at all [68 emulated layouts](CHECKS.md#responsive-ui-checks), rotating languages by size. Sampled the artwork and captions, accessed cards during the reveal and skipped the finales. Neither 34 px hinge layout blocked the controls on retry after timeouts. On representative phones, checked Standard, reduced motion, forward replay at 1× and 4×, seeking, spectators, rotation and reconnect. These were separate walkthroughs from the performance runs.
- Checked both challenges, five preview outcomes, locked and earned choices, library search and filters, Profile and the room picker in all 12 translations on 11 Chromium and 3 WebKit layouts. Checked reduced-motion stills and measured the enabled controls separately. Rechecked the narrowest layout after fixing split words and aligning the selector with the replay button.
- Played both challenges from normal deals using the unmodified **On the Record** and **Worlds 2026 · sebastiank** lists. Seed `duet81` won on the second Deep Dive steal. With seed `duet46`, Orbital Superiority flatlined a tagged Runner at six of seven points with three cards in grip. Tested misses including separate Deep Dives, a later ordinary breach, a different fatal source, the wrong points gap and an immediate points win. The PostgreSQL test resumed a double steal after rewinds and a cold reload. The winning agenda stayed identifiable in playback.
- Profiled all five outcomes on the production table and match result with the same legal moves, Standard reveal and equipped. Both profiles already owned the rewards. The Deep Dive finish in this comparison stole just one agenda on the second access. Ran 60 updates through cleanup in background Chrome on Metal at 390×844 with touch and 1366×768, both at 2× scale. Each outcome and design started in a fresh browser, repeated from the acting seat and then switched to the opponent. Used Steady, static card art and local assets. All 120 custom animation tracks were eligible for GPU compositing throughout their motion.
- In equipped first-use runs, 4 of 3,050 compositor delivery intervals exceeded 16.7 ms, longest 33.34 ms. In repeats, 5 of 6,599 exceeded the target, longest 25 ms. Two were in setup, three in motion and none in cleanup. Chrome flagged 21 partial and 9 dropped updates in repeats. All drops were in setup. Standard repeats exceeded the target in 6 of 4,843 intervals, including an isolated 367 ms gap on desktop during the damage receipt. The effects run for different lengths. Median time to the first full update was 59.8 ms standard and 80.5 ms equipped on first use, and 40.5 and 40.4 ms on repeat.
- The performance runs used projected matches and exclude network latency. They preceded a score-caption spacing correction, a guard against repeated tag receipts and consolidation of shared timing constants. These are offscreen Chrome measurements on an M3 Max. Physical phones and screen readers remain untested.

## Measured Response flatline · December 18, 2026

- Compared the payment flyby and nonlethal design with the previous build. Their paths and timing are identical. The existing What’s new entry already announces the equipped flatline.
- Passed 888 checks across the [68 emulated layouts](CHECKS.md#responsive-ui-checks), including both seats live and in forward playback, reduced motion, seeking, opening a finished game, standard reveals, hidden sources and the wrong seat’s choice. Sampled 32 points in the scene. Both halves cleared the edges of the card and stayed in the pane, clear of Skip. Interruption left no active effects.
- Profiled the old and new equipped flatlines in 32 runs, alternating order across eight fresh background Chrome profiles at 390×844 and 1366×768, both at 2× scale. All 14 revised tracks were eligible for GPU compositing. Neither design needed layout or paint during impact. In cold runs, each design had one 25 ms interval on mount. In warm runs, the previous scene exceeded 16.7 ms once in 4,003 intervals and the revised scene twice in 3,980. Each had one 25 ms mount. The revised scene also had a 100 ms gap near impact on a nearly saturated desktop. Several Chrome threads waited then. The stall did not recur in the reversed comparison, and its cause remains unconfirmed.
- Cold runs had 0 partial and 6 dropped updates before the change and 3 partial and 9 dropped after. Warm runs went from 7 partial and 3 dropped updates to 3 partial and 14 dropped. Ten drops were in the 100 ms gap. Median renderer CPU time over the ending went from 52.86 to 54.14 ms. Physical phones and screen readers remain untested.

## Measured Response · December 18, 2026

- Tried Achievements, Personalize and the room picker in English on 68 layouts and in all 12 translations on nine Chromium and three WebKit sizes. After shortening the challenge, fixing Reset wrapping and preserving more thumbnails in portrait, repeated 78 checks across all 13 languages on 320×568, 390×844 and 568×320. On a 568×320 phone, the English waiting-room challenge needs a short scroll to read the last line.
- Exercised the payment window, delayed hit, paid prevention, lethal hit and Skip for both seats in matches at all [68 emulated layouts](CHECKS.md#responsive-ui-checks). Sampled the moving artwork, checked its bounds and used the actual decision buttons. Thirteen WebKit cases reported canceled account requests during scripted navigation. All passed when opened directly at the match. Also tried standard and reduced motion, immediate hits and delayed lethal damage on 390×844 Chromium and 568×320 WebKit.
- Earned No refunds in a two-player game on both phone layouts. Only the Corp received it. Tried Preview and Equip on the result and reloaded. The first flatline used the standard scene. Verified the equipped choices in guest replay at double speed and on the public spectator link. The unplayed cards stayed hidden. A choice belonging to the other seat did nothing. The spectator walkthrough required the public link without a private seat request.
- All 276 focused rules, reward, account, continuation, match, spectator and playback tests passed. The real payment survived a cold reload. Rewinding past the payment and dealing lethal damage on a later turn both kept the award locked. The build, packaging, types, release history and language checks passed.
- Compared four paired portrait runs of the equipped flatline at Steady speed with and without the board flashes underneath the finale. Skipping them removed one layout, seven style recalculations and four paints during cleanup in every pair. Median renderer CPU time fell from 59.78 to 52.28 ms over the sample. Neither version delivered late or partial frames or dropped frames after mount. Both had some partial and dropped frames at mount. All 13 moving tracks could use GPU compositing. Under high host load, the first flatline stalled for 680 ms before the shockwave started. The stall did not recur in two fresh profiles. This comparison does not establish a fix for the first-use stall.
- In background GPU Chrome at 2× scale, sampled the four wider designs from the previous update in 24 portrait views of recorded positions on the game table. All 48 moving layers were composited. In the warmed visible windows, 0 of 944 intervals exceeded 16.7 ms versus 1 of 893 with standard reveals. There was one partial frame and no drops with the designs. A first Jeitinho install had a 275 ms gap during a GPU thread wait. In Achievements, all 60 moving layers across these four previews and Blast radius were composited. No intervals over 16.7 ms in 867 first-use and 1,692 warmed intervals. The custom and standard samples each dropped five frames when mounting the warmed previews.
- Across desktop and portrait, all 36 measured flyby and hit layers were composited. Initially, 0 of 1,805 warmed active intervals exceeded 16.7 ms (0 of 1,807 with standard reveals). A 267 ms first-use stall during the prompt lift did not recur in a fresh session. Moving the backdrops after landing measurements reduced synchronous layouts from five to four in all 20 pairs across Blast radius and Polar night. This did not improve frame delivery. The original and revised code had two and three 25 ms gaps respectively, each over 226 intervals and with five partial updates.
- Separating the hand lift from the queued fade let Chrome composite all eight animations on the moving tile. Previously none qualified. Across four repeated opponent flips, 25 ms gaps fell from 4 of 245 intervals to 0 of 241, partial updates from 8 to 0, with no dropped frames in either sample. Median renderer CPU time fell from 34.42 to 22.32 ms in the lift window. Repeated Measured Response and End of the Line in both seats at 68 layouts after the changes. The sleeve, reveal, backdrop, hit, cleanup and input all passed. Two early WebKit samples passed on retry. The final positions of the fading tiles agreed within half a pixel. Rebuilt, rechecked types and release history and reran 45 achievement, board event and match transition tests.
- The final build passed 1,242 finale checks across the 68 layouts. Four warmed portrait runs per choice had no intervals exceeding 16.7 ms during the play and hit (1,168 equipped, 1,130 standard). Including startup, fade and cleanup, one of 1,907 equipped intervals and two of 1,874 standard intervals took 25 ms. At startup the equipped samples had three partial and two dropped updates, compared with two partial and four dropped for standard. The fresh run had two 25 ms gaps. All 16 carriers and 24 effect layers were eligible for GPU compositing.
- These checks use emulated layouts and input. Physical devices and screen readers remain untested. Desktop GPU traces do not measure phone performance.

## Jeitinho, flatline and R&D exhaustion · December 18, 2026

- Checked the three new finales in both seats at all [68 emulated layouts](CHECKS.md#responsive-ui-checks), including every Duo profile. All 816 live and forward playback cases passed. Rechecked Superdeep Borehole on nine layouts. The last move no longer sends a fourth Jeitinho across the three scoring cards. Checked the artwork, captions and Skip at eight points in the transition, dismissal, rewinding, seeking, returning to a completed match and reduced motion. WebKit reported a ResizeObserver warning while loading a tablet view on each sweep. No foreground clipping or overlapping card flights appeared.
- Checked public and private fatal sources, hand-size flatlines, missing outcome details and old recordings. A failed draw can leave cards in R&D. Only show the count when the view reports how many the Corp needed. In two-player browser matches at 390×844 in Chromium and 568×320 in WebKit, earned Cold calculation and Burn after reading, equipped each reward from the result and reloaded. Only the Runner saw the sabotage reminder. Only the winner received each award. Neither ending repeated on reload.
- Tried all three animation rewards in Achievements at all 68 layouts. Checked the progress and filters, descriptions, focus, hover, hold, tapping, preview, equipping and returning to Profile. Tried translated and English searches, filters, clearing an empty result and switching through all nine cards in each of the 12 translations at nine Chromium and three WebKit sizes. At 320 pixels wide the Close button overlapped search. Fixed the heading height and Russian column widths and checked the revised styles in another 96 cases near the width thresholds.
- Repeated Jeitinho with the three separate strikes and the split skyline. All 272 live and playback views and 40 additional cases passed. Sampled the transition at 26 points. All three prints and the caption fit. Repeated the lethal Polar night animation in 272 views. The wider lights fit and stayed clear of Skip. It stayed off in 104 controls including older recordings and the wrong seat's choice. Neither sweep repeated the WebKit warning. Also checked the equipped hit from each seat in live Chromium and WebKit matches.
- Checked Molten core at all 68 layouts with the Corp's choice, only the other seat's choice, no choice and reduced motion. The facedown install stayed private. After tapering the fractures and containing the overlay, repeated all 136 equipped views. The paths cleared the title, tokens and rules. The scroll areas did not grow.
- In live matches at all 68 layouts, checked the wider Chastushka shards and the nonlethal End of the Line aurora for both seats, their bounds, keyboard dismissal and the short landscape relay. Checked Jeitinho installs at all 68 layouts with adjacent cards. The blade cleared titles and left the cards clickable. The rig's scroll area stayed the same at eight points in the stroke. Tried Escape, reducing motion mid-flight, solo and guest replay. Repeated representative cases using the checkout's bundle on isolated servers. After sharing the two knife parts by name, verified identical paths and animation frames.
- Tried the picker in Profile and a waiting room in English at all 68 layouts. Two Chromium timeouts passed on retry. Repeated all 12 translations with the bundled styles at 320×568 and 568×320 and Russian at 485×320 and 580×720 in both engines.
- The build, packaging, type, language and release checks passed. Of 253 focused rules, rewards, account, match and replay tests, three database tests timed out under load. All three passed when rerun one at a time. Repeated the achievement and match boundary tests after changing the victory timing.
- These are background browser checks with emulated input. Physical devices and screen readers remain untested. Scenery can crop at the mat edge, and an offscreen install does not pan the table.

## More card animations and unsaved edits · December 18, 2026

- At all [68 emulated layouts](CHECKS.md#responsive-ui-checks), tried leaving Personalize with a draft using Back, browser history, Home and Escape. Checked Save, Discard changes, Keep editing, immediate Cancel, reverting edits, focus and rotation. Repeated Back and jumps over two entries preserved the draft and the forward history. One Chromium timeout at 1280×600 passed on retry. Tried older history entries in both engines and canceled a real reload in desktop Chromium. Native reload and close warnings depend on the browser. Browsers without the Navigation API can miss a jump across several entries created before the update.
- Tried the six-card picker in Personalize and the waiting room at all 68 layouts. Checked the sorted list, stepping in both directions, rotation with the list open, locked and earned designs, repeated previews, reduced motion, Save, Cancel, Reset and persistence across reload. Also tried a sample catalog with 128 cards. The Achievements walkthrough passed at all 68 layouts after one tap timeout passed on retry.
- Checked the picker, unlock help, challenges and unsaved changes dialog in all 12 translations at nine Chromium and three WebKit sizes. Some sweeps used the revised styles with an earlier build. Repeated all 12 translations on the final build at 320×568 and 568×320 in both engines. Also checked the profile actions with the maximum achievement count in all 13 languages at 26 pane widths from 296 to 1040 pixels. The Russian label and the count now fit without breaking a word or splitting the count.
- Tested all four revised table designs in both seats at all 68 layouts. Of 544 equipped views, 542 showed the effect. On the inset 667×320 layout Wildcat Strike used the compact caption in both seats to leave room for the decision. No premature faces appeared. All 272 reduced-motion views skipped the effect. Before revising the artwork, also tried both Wildcat Strike choices, and 1,088 views with standard reveals or only the opponent’s design equipped.
- Checked the Superdeep Borehole finish for both seats at all 68 layouts, live and in forward playback. The counter, card, caption and Skip fit the active pane. Tested dismissal, rewinding, seeking, opening a completed game and reduced motion. In a two-account game at 390×844 in Chromium and 568×320 in WebKit, finished a first Borehole win, previewed and equipped the reward from the result and reloaded. Only the winner received the reward. No finale played again on reload.
- Background Chrome at 390×844 on an M3 Max composited all moving layers in the revised designs. During two warmed runs of each, none of the 861 observed frame intervals while the design was active exceeded 16.7 ms. A 142 ms stall before the first Borehole effect did not recur. Across five victory sequences Chrome flagged 18 partial or dropped frames or other smoothness issues as the result first mounted. The counter, split and fade had no flags. These short runs on a busy desktop do not measure phone performance.
- The build, translation and packaging checks, release history and 153 focused tests passed. Browser checks used emulated input. Physical devices and screen readers remain untested.

## Profile navigation and motion · December 18, 2026

- Walked through My profile and Personalize at all [68 emulated layouts](CHECKS.md#responsive-ui-checks). Checked browser Back and Forward, reload, keeping Solo progress selected on return, focus, rotation, help, previews and all five categories. Back discarded the unsaved appearance draft. Save persisted the changes. Guests and invalid visitor links stayed out of the editor. Restoring motion after a preview left it paused until the next press of Preview. Chromium at 594×406 and 385×571 timed out once each and passed on retry. The player artwork walkthrough also passed at 320×568 in both engines.
- Opened Personalize and Achievements and went back in English and all 12 translations in Chromium and WebKit at 320×568, 568×320, 851×700, 1024×768, 1180×820, 1280×720, 1366×768, 1440×900 and 1920×1080. All 468 round trips passed. The titles fit where visible, the profile stayed inside the viewport and focus returned to the button that opened each section. The check at 851 pixels covers the first width that shows the navigation title. The smaller sizes hide it.
- Walked through Achievements with motion on at all [68 emulated layouts](CHECKS.md#responsive-ui-checks). Checked rapid filter changes, expanding and collapsing groups, the progress meter, reward tooltips, previews, equipping and restoring animations and prints, and inspecting Heist forms. Turning on reduced motion during a filter change or while a dialog closed left the selection and focus intact. Also tried German, Polish and Russian with reduced motion saved in the game at 320×568 and 568×320 in both engines.
- Both waiting room editors passed at all 68 layouts. Checked help, locks, previews with motion on and off, saving and canceling animation choices, resetting both cards, focus return and account sync. Tried the nested card picker in both Personalize and the waiting room with 128 sample cards at 390×844 in Chromium, 568×320 in WebKit and 1440×900 in both. The sample catalog used a shared thumbnail. The Chromium phone case timed out once and passed on retry.
- Some walkthroughs ran before the last change to the profile header fade. All 468 translated round trips ran on the final build. WebKit holds used synthetic pointer events. The test that interrupted the category dialog fade clicked Close programmatically. Physical devices and screen readers remain untested.

## Visual category picker in Personalize · December 18, 2026

- Checked all five categories and their help in English and 12 translations at each of the [68 emulated layouts](CHECKS.md#responsive-ui-checks). Of the 884 combinations, 572 used the compact picker and 312 showed the full strip. All 4,420 selections and help popovers passed. Checked the artwork, current choices, accessible names and descriptions, visible actions, touch targets and placement within the active pane.
- Tried long translated choices in the picker and tooltips. Checked the final tablet spacing in both engines and all languages at pane widths of 704, 710 and 744 pixels using CSS in the browser. Thumbnails stayed aligned. The Russian playmat label can wrap at a word boundary near 704 pixels. Long Japanese choices can use multiple lines in the list.
- Walked through the editor in English on all 68 layouts. Checked the category menu and info control with tap, hold, hover, keyboard and mixed input, including closing with Escape and returning focus after rotating with the menu open. Checked previews, locked designs, Reset, full artwork, canceling a draft and saving all five preferences across reload. One Chromium tap at 667×375 passed on retry. WebKit used Option-Tab and synthetic holds. The updated player artwork walkthrough also passed in both engines at 320×568. Physical devices and screen readers remain untested.

## Help in the appearance editors · December 18, 2026

- Checked the five Personalize categories and four animation reward dialogs in English and all 12 translations on the [68 emulated layouts](CHECKS.md#responsive-ui-checks). All 4,420 category tips and their accessible descriptions matched the selected language. All 3,536 reward dialogs and 1,768 reward help popovers fit horizontally. The popovers fit without scrolling. Longer dialog text can scroll vertically in 71 of the 884 combinations. The full English **Full house** challenge now fits at 320×568.
- Tried each reward interaction in one language per layout, cycling through all 13. Checked hover, hold, tap, keyboard focus, Escape, returning focus to the reward, Equip and Use standard reveal. Locked challenges stayed visible. On WebKit the hold checks used synthetic pointer events. No physical device or screen reader was used.
- Walked through all five Personalize categories in English at each layout. Tapping another category selected it immediately. Tapping the selected category, holding, hovering or focusing showed its current choice and visibility. Checked Escape, the full artwork caption, rotation, canceling, saving and reloading. Four Chromium timeouts passed on retry. Keyboard navigation in WebKit used Option-Tab on this Mac. The animation choices and Preview fit with motion on and off. Reset needed a short scroll in 73 of the 884 combinations.
- Both waiting room editors passed the English walkthroughs across all 68 layouts, including two Chromium retries. Headings and controls fit across all 884 combinations. Checked translated tooltip placement in 338 narrow, short, hinge and safe-area combinations. One WebKit batch passed on retry after waiting for the account to load before navigating. The animation checks used the two supported cards.
- Disconnected a signed-in Chromium session at 390×844 while editing in a waiting room. Both the card back and animation dialogs showed Offline, then cleared the warning on reconnect. The account panel still reports the sync state. These checks did not trigger a failed save or a conflict.

## Localized profile and waiting room · December 18, 2026

- Checked English and all 12 translations at each of the [68 emulated layouts](CHECKS.md#responsive-ui-checks) in headless Chromium and WebKit. The 884 combinations included short landscape phones, all ten Duo sizes, hinges, safe areas and mixed input. In Personalize, the two cards, reveal choices and Preview fit on opening with motion on or off. Reset sometimes needed a short scroll. Retested the toolbar with long translated selections, including German at 1024×768. Panes under 1000 pixels wide show the five category labels without thumbnails or secondary labels.
- Measured all 18 achievement tooltips in each combination. With the tile scrolled to the center, the tooltip fit inside the active pane without covering the tile or needing to scroll. Opened the four animation details and two Heist prints, including the longest locked title in each language. Equip stayed visible. Longer descriptions needed vertical scrolling in 188 combinations.
- Walked through Achievements on the final build at all 68 layouts, cycling through the 13 languages. Checked hover, focus, hold, Escape, live and still previews, equipping and restoring rewards, all four Heist forms, nested card inspection, filters, collapsing sections and equipping all unlocked prints. WebKit holds used synthetic pointer events.
- Repeated the layout checks with a browser-only library of 128 event and operation cards in Personalize and the waiting room. Search, filters, Cancel and Save stayed reachable. Long German and Russian words can break across lines on narrow screens. Each row grows to fit its label. Only Sure Gamble and Hedge Fund have designs in the game.
- Walked through the two-card and 128-card editors across all 68 layouts in English. Checked stepping, search, filtering, empty results, nested dialogs, focus return and profile sync. Six Chromium timeouts passed on isolated retries. The library layout checks and those retries reused one thumbnail for the sample cards. The visual comparisons used the matching artwork.
- In English at all 68 layouts, canceled a draft, saved all five appearance choices together and checked them after reload. Tried both table previews, full artwork, Escape and rotation. One Chromium artwork check passed on retry. Some layout checks applied the latest CSS in the browser before the final build. Retested affected widths and languages after the last spacing and font changes. Physical devices and screen readers remain untested.

## Animation picker and reward tooltips · December 18, 2026

- All [68 emulated layouts](CHECKS.md#responsive-ui-checks) passed in headless Chromium and WebKit. Checked the Personalize toolbar, drafts across sections, the waiting room, locked previews, reduced motion, Save, Cancel, Reset all animations and account sync. Repeated the picker checks with a browser-only catalog of 128 event and operation cards using the existing designs. Checked name search, side and unlock filters, empty results, alphabetical order, stepping across the ends, selection after reopening, nested dialogs, focus and rotation. Only the two supported cards were saved to test accounts.
- Checked the 18 illustrated achievement tips across the same layouts. Verified that only one opened, stayed in the active pane and kept its tile clear. Tested moving between rewards by keyboard and mouse, holding to read, Escape, the detail dialog and focus return. On very short screens the tip can scroll. Checked scrolling with arrow keys while focus remained on the tile. WebKit holds used simulated pointer events.
- All 96 two-card translation checks passed in Chromium and WebKit at 320×568, 390×844, 568×320 and 1440×900, including the 1040-pixel profile toolbar. Tried a three-card catalog in German, Japanese and Russian at 320×568 and 1440×900 in both browsers. All 12 passed after fixing label wrapping and waiting for the profile to load before substituting the test catalog. Other tabs can shorten long secondary labels such as a banner name. Physical devices and screen readers remain untested.

## Compact profile achievements · December 18, 2026

- All [68 emulated layouts](CHECKS.md#responsive-ui-checks) passed in headless Chromium and WebKit. Checked both sections, all four filters, empty filters, keyboard focus, Escape, hover and hold, rotation, reduced motion and the four animation previews. Tried individual and bulk art changes, form inspection, unequipping under the Equipped filter, reload, browser Back and the existing Heist link. WebKit at 385×571 passed on retry after a rebuild put the refresh notice over Home. Rechecked filter expansion and tooltip status across all 68 layouts. WebKit at 594×406 timed out loading the profile and passed on retry. Also earned Bull run and equipped its animation from a match result at 375×667.
- In English at 390×844, with three rewards unlocked, all 18 fit on screen together. The animation grid shrank from 632 to 106 pixels tall and the Heist grid from 1,261 to 386. In an isolated 114-reward sample with 96 numbered copies, 22 animations fit before scrolling on that phone and 36 at 1440×900. Reached the last item, filtered the list and collapsed it to reach Heist.
- Checked all 12 translations across eight Chromium layouts, including both hinge orientations and short landscape. Rechecked the smallest phones in Chromium and WebKit after adjusting long labels. WebKit long presses used simulated pointer events. Physical devices and screen readers remain untested.

## Achievements in My profile · December 18, 2026

- All [68 emulated layouts](CHECKS.md#responsive-ui-checks) passed in headless Chromium and WebKit. Opened Achievements alongside Personalize, visited both profile tabs, returned with Back, reloaded and checked visitor privacy. Exercised the four previews, reduced motion, equip and restore, card forms, bulk art changes and the waiting room. Removed cosmetic controls from guest and account Settings. Guest profile links required sign-in. Preexisting guest selections stayed inactive.
- Used prepared matches for a Bull run win as both an account and a guest. Only the account could equip it. Checked a guest Security IV debrief and Overdrive inspection. The vertical fold at 951×585 in Chromium needed a retry when a new build arrived. WebKit at 375×667 and 667×375 missed a transient notice. All three passed on retry. After aligning the badge with the name, rechecked the result and Equip action on all 68 layouts.
- Checked keyboard focus, Escape, an interrupted save followed by retry and reload, and the updated [profile artwork walkthrough](tests/audit/playerArt.mjs) in desktop Chromium. All 144 translated profile checks passed on touch at 320×568, 568×320 and 390×844 in both browsers with locked and earned rewards. Guest prompts and live awards were exercised in English. Physical devices and screen readers remain untested.

## Achievements · December 18, 2026

- Walked through guest Settings, My profile, Personalize, the waiting room, the Safehouse and the match result across all [68 emulated layouts](CHECKS.md#responsive-ui-checks) in headless Chromium and WebKit. Checked locked previews, all four goals, Save, Cancel, Reset, Escape, focus return, rotation, reduced motion, account sync, guest reload and blocked storage. Verified that visitor views omit achievements. Checked counts, old prints, all four forms of a Heist card, individual equip and restore, and bulk changes.
- On each layout the Runner stole two agendas. The Corp played two Hedge Funds while trailing 0–4. Checked the reminder, made another move while it was visible, won by concession and equipped Bull market from the result. Used sample unlocks for the other gallery controls. Fixed an overflowing result button. Chromium timed out at 382×580, 382×618 and 820×1180 and passed all three on retry.
- All 144 translated walkthroughs passed in guest Settings and account Personalize at 320×568, 568×320 and 390×844. Four Chromium timeouts passed on retry. The live notices were tested in English. Physical devices and screen readers remain untested.
- Compared 50 untargeted Medium AI games, 25 each with the starter lists and Built against Docklands. Evaluating both seats as players, none qualified for any final animation goal. A separate policy aiming for each goal won by points against Medium with ordinary starter decks, without rewinds or concessions. The Runner earned Full house and All in together in a 6–5 win. The Corp trailed 0–4 for Bull run and won 7–4. These checks establish feasibility and do not measure human success rates.

## Choosing card animations · December 18, 2026

- Opened guest Settings, all five Personalize sections and the waiting room on all [68 emulated layouts](CHECKS.md#responsive-ui-checks). Tried all four designs and the standard reveal. Checked Preview, switching cards, reduced motion during playback, Reset, Save, Cancel, Escape, restored focus, rotation, keyboard and mixed input. Checked guest reload and blocked storage, account persistence, changing sides and the absence of the room editor for ready and unseated players.
- Rechecked narrow screens after grouping Save and Cancel and tall phones after enlarging the preview. In landscape at 844×390 and 933×392, scrolling brought the room button above the bottom safe area. A desktop Chromium timeout passed on retry. Checked all 12 languages in all three editors at 320×568 and 568×320 and in guest Settings and Personalize at 390×844 in Chromium and WebKit.
- In a live room at 1440×900, the Corp chose Vault lock and the Runner chose Bull market. Sent the Corp’s Hedge Fund play over the socket and matched the visible Vault lock paths in both seats and the public spectator view. Stepped through the Runner’s replay and checked the same paths. Used disposable accounts and headless Chromium. Physical devices and screen readers remain untested.

## Playing with custom reveals · December 18, 2026

Compared the artwork, keyframes and width of each implemented design against its preview. All four matched. With each seat viewing the same public play, exercised 1,496 plays across the [68 responsive configurations](CHECKS.md#responsive-ui-checks) in Chromium and WebKit. All 544 custom reveals showed the playing seat's choice even when the other seat preferred a different design. Missing, invalid and opponent-only choices and an unrelated card all kept the standard reveal.

Checked mat bounds, captions, hidden hands, back-to-face turns, pointer access, Escape, resize and reduced motion. At 390×844 also checked rejection of another card's design, compact reveals with and without a hand slot, a narrow mat, run relay, lockdown dock, a tap during the reveal, rapid replacement, rewind and reduced motion during play. These were emulated table checks with projected snapshots. Physical phones remain untested.

## Card-specific play reveal prototypes · December 18, 2026

Tested a scratch build with two designs each for Sure Gamble and Hedge Fund before adding personalization. Both seats saw the full card with all four designs and with no design across the [68 responsive configurations](CHECKS.md#responsive-ui-checks). Creative Commission kept the ordinary reveal. All 952 plays passed checks for concealed hands, flip timing, readable captions, pointer access, fit at nine sampled poses and cleanup. Reduced motion suppressed the reveal in every configuration.

At 390×844 in both browsers, checked a run relay, a lockdown dock, insufficient width, faster playback on input, another copy replacing the current play, a branch rewind and enabling reduced motion mid-flight. Forced a caption-only reveal after takeoff preparation. All four layers canceled with or without a hand slot. These checks used the real table with projected game states. Physical phones and other printings remain untested.

Profiled real opponent plays at Quick with static art at 1440×900 and 2× pixel density in background Chrome for Testing 149 on an M3 Max with Metal compositing and rasterization. Excluded one warm-up per design and card, then rotated through all six orders. All 96 added animations composited. During the 544 ms from full face to release, no interval exceeded 16.7 ms with effects (0/1,413) or without (0/751). Neither group had partial or dropped frames in that window.

Median registration took 0.134 ms with effects and 0.013 ms without. Neither forced layout. Both had five layouts in the median board update and one during the hold. Chrome sampled four additional elements each tick. Median main-thread time over the hold rose from 17.1 to 25.0 ms, partly in style and pre-paint. Takeoff still had partial and dropped frames in both groups. One 25 ms gap occurred during the later Archives landing. These are offscreen compositor measurements.

## Daybreak lead and repeated credit chimes · December 18, 2026

Listened to Daybreak’s opening, high chorus and ice encounters before and after the change, plus rapid gains and spends over the music. At 48 kHz the six comparisons matched the selected previews within 0.00000012 of full scale. In a scripted match with effects muted, the other three scores matched the previous build to the same precision.

Chromium and WebKit rendered bursts of credits, scene changes and rapid soundtrack switches at 24, 44.1 and 48 kHz. All 18 comparisons matched the previews within rounding error. Across 12 full playlist runs in the lobby and at rezzed ice, the music returned to Trace Seven without clipping or a silent 100 ms interval. Captured the local game mix in both browsers and checked that Mute all suspended the audio engine.

Both seats passed all [68 emulated layouts](CHECKS.md#responsive-ui-checks), including short landscape phones and every iPhone Duo layout. Checked soundtrack selection, Effects previews and silence at zero, three quick credit gains, and the first chime after the audio engine slept with Music off. Physical speakers and Bluetooth latency remain untested.

The build, release history, all 12 language packs and 3,279 automated tests passed. Verified the rebuilt JavaScript and CSS against the restarted local server.

## Short glass sound for ice breaks · December 18, 2026

Compared the game with the selected Relay boost and Splinter break at 75% glass. At 48 kHz, single and grouped breaks matched the preview within 0.00000012 of full scale, alone and over Trace Seven. Listened to both and to a live recording of three subroutines breaking. The last glass tones fade within 151 ms of the last crack.

Chromium and WebKit each rendered 65 combinations of timing and subroutine count at 24, 44.1 and 48 kHz with Effects at maximum. Verified the scheduled gains, starts and stops against the preview. All 390 sequential comparisons matched within rounding error, with no clipping or sound after the cue ended. One parallel comparison in WebKit at 48 kHz differed. Four repeats at that rate matched.

Both seats passed the [68 responsive configurations](CHECKS.md#responsive-ui-checks), including short landscape phones and all iPhone Duo layouts. The Runner’s first crack followed the visible flash. The Corp heard an immediate break with Reduce motion. Also checked three boosted subroutines, two without a boost, Effects off, and the audio engine returning to sleep with Music off. On a short phone, the initial test for an unboosted break selected the card with its overhanging badge. The Break all button passed in both orientations.

On desktop, checked forward replay at ½×, 1×, 2× and 4× in both browsers. Stepping back cancelled a pending crack. Scrubbing stayed silent. Physical speakers and Bluetooth latency remain untested. The build, all 12 language packs, release history and all 3,258 automated tests passed. Verified that the restarted local server served the rebuilt JavaScript and CSS.

## Daybreak and Low Orbit melodies and grooves · December 18, 2026

Compared Daybreak and Low Orbit with `83bdb076` at equal loudness. Listened to the openings, choruses, stretches without the upper melody, rezzed ice, results and playlist transitions. Also checked mono excerpts with bass and treble reduced. At desktop defaults the complete home pieces measured −30.6 and −30.9 LUFS respectively. The table arrangements measured −31.8 and −31.7 LUFS. With Music and Effects both at maximum, the same scripted run peaked at −4.6 dBTP on each. Speech lowered the Story music by 9.4 dB through a half-second pause.

The melodies, rhythms and ending chords for Trace Seven and Night Transit matched the previous build. The 48 kHz comparison caught an unintended change to one Night Transit note. After restoring it, the full home and table recordings, Story openings and runs with and without effects matched the previous build within 0.00000012 of full scale. Also compared the full Trace Seven run and Story arrangements.

Chromium and WebKit rendered the complete cycle, its return to Trace Seven and two manual switches at 24, 44.1 and 48 kHz, both at home and at rezzed ice. After lengthening the decay of Daybreak’s short chords, all 12 renders passed without clipping or a silent 100 ms interval. In a separate 44.1 kHz test, Daybreak peaked at 39 simultaneous voices and Low Orbit at 49 during play, up from 28 and 29. Both browsers returned to silence after rapid track changes and Stop.

Settings and a two-player match each passed all 68 [responsive configurations](CHECKS.md#responsive-ui-checks), including short landscape phones and all iPhone Duo layouts. Checked What’s new, keyboard and touch selection, mute, volume at zero, reload, rotation, safe areas and switching tracks during an encounter. Checked the picker and the new release note in all 12 translations at 320×568. Verified the break timing with and without reduced motion, both results with Effects off, a Story defeat, Skip at Relaxed and Quick with Music off. Walkthroughs used muted output and selected native options directly. Physical devices, OS menus, battery use and speaker or Bluetooth latency remain untested.

The build, language checks, release history and all 3,258 automated tests passed. The restarted game server served the rebuilt JavaScript and CSS.

## Original theme and electronic variations · December 18, 2026

Compared stereo renders at 48 kHz with the game before the audio revisions (`d4c5102b`). The restored Trace Seven home piece and Story opening matched to within 0.00000012 of full scale. With the earlier fix for clicks at note onset applied to the reference, the complete table, Story and run arrangements matched to the same accuracy. Night Transit also matched the preceding build to that accuracy on its own.

Compared Daybreak and Low Orbit with the previous arrangements at equal loudness, including the quiet passages at the table and the same run through rezzed ice. Listened to the track changes and to mono excerpts limited to 350 Hz–5.5 kHz. At desktop defaults the four full home pieces measured −30.7, −31.5, −30.9 and −30.9 LUFS in playlist order. With both sliders at maximum, the loudest scripted match peaked at −2.0 dBTP. Story music stayed 9.4 dB quieter through a half-second gap in speech.

Chromium and WebKit rendered a complete cycle, the return to Trace Seven and two manual track changes at 24, 44.1 and 48 kHz. Repeated this with rezzed ice active. All 12 runs passed without clipping or a silent 100 ms interval after startup.

Settings and a two-player match each passed all 68 [responsive configurations](CHECKS.md#responsive-ui-checks) in muted browsers, including short landscape phones and every iPhone Duo layout. Checked What’s new, all five soundtrack choices, keyboard and touch, mute, volume at zero, reload, rotation and safe areas. Checked all 12 translations at 320×568. Switched tracks during an encounter, checked the break with and without reduced motion and heard both endings in the renders. Also checked both results with Effects off, a Story defeat, Skip at Relaxed and Quick with Music off. Automation selected native options directly. Physical devices, OS menus and speaker or Bluetooth latency remain untested.

The build, release history and language checks passed. The public guest registration test reported a broken pipe during the first full suite. All 3,258 tests passed on a fresh run. Verified that the restarted local server served the rebuilt JavaScript and CSS.

## Low Orbit and adaptive match audio · December 18, 2026

Compared the three revised pieces with the previous build and Low Orbit with its first draft. Rendered the score and effects in stereo at 48 kHz. Listened to mono excerpts with and without a 350 Hz–5.5 kHz bandpass. Compared the four encounter arrangements, the same agenda chime over four chords and the lead into both endings. At desktop defaults the full home pieces measured −30.8, −31.5, −31.2 and −30.5 LUFS in playlist order. With both sliders at maximum, a scripted run through victory peaked at or below −2.9 dBTP on every track. Story music stayed 9.4 dB quieter across a half-second gap in speech and recovered afterward.

Chromium and WebKit played all 1,920 eighths of the 10-minute, 26-second cycle, the return to the theme and two manual changes at 24, 44.1 and 48 kHz. Repeated the cycle with the rezzed ice arrangement active. A 24 kHz render caught a spike at a hi-hat attack. Starting each voice at zero gain removed it. The final renders had no clipping or silent 100 ms interval after startup.

Settings and a two-player match each passed all 68 [responsive configurations](CHECKS.md#responsive-ui-checks) in muted Chromium and WebKit. Checked What’s new, guest and signed-in settings, all five choices, keyboard and touch, volume at zero, mute, reload, rotation, safe areas, short landscape phones and every iPhone Duo layout. At 320×568 checked all 12 translations, recovery from an invalid choice and rotation of the opening track. At 669×867 the last choice initially crossed the fold. After adjusting the picker, all five were reachable at three scroll positions in the upper pane.

Switched from Night Transit to Daybreak to Low Orbit at rezzed ice. Checked the boosted crack against the animation, an immediate break with Reduce motion, Skip at Relaxed, Quick with Music off and a Story defeat. With Effects off, the music still resolved to major for the winner and minor for the loser. Selected native options directly where the OS owned the menu. Physical devices, OS menus and speaker or Bluetooth latency remain untested. The build, release history, language checks and all 3,258 tests passed. The restarted server served the rebuilt JavaScript and CSS.

## Daybreak and Night Transit arrangements · December 18, 2026

Compared the revised pieces with the previous home, Story and match arrangements. Listened to the openings in mono with frequencies below 320 Hz and above 5.5 kHz reduced. At desktop defaults, the full home pieces measured −31.3 LUFS for Daybreak and −31.6 LUFS for Night Transit. Each changed by 0.3 LU. The original theme and its match excerpt matched the earlier renders to within 0.00000012 of full scale.

Chromium and WebKit each played through all 1,536 eighth notes of the cycle and two manual changes without clipping or a silent 100 ms interval. The build, release history, language checks and all 3,219 tests passed. Verified that the restarted local server served the rebuilt JavaScript and CSS.

The muted two-player walkthrough passed all 68 [responsive configurations](CHECKS.md#responsive-ui-checks). Three Chromium cases timed out during the rebuild and passed when repeated on the finished build. Checked both pieces and the switch between them during an encounter, break timing with and without reduced motion, and both results. Physical devices and speaker latency remain untested.

## Soundtrack picker and action cues · December 18, 2026

The Settings walkthrough and the two-player match walkthrough each passed all 68 [responsive configurations](CHECKS.md#responsive-ui-checks) in Chromium and WebKit. Checked guest and signed-in settings, all three pieces, Cycle all, volume at zero, mute, reload, keyboard, taps, and rotation on ordinary touch layouts. At 320×568, checked all 12 translations and recovery from an unknown saved choice in both browsers. The picker now leaves space for the bottom safe area on short landscape phones. In play, the Runner switched from Night Transit to Daybreak during an encounter, then boosted and broke the ice. Checked the Corp's reduced-motion cues, both results and natural decay. Where the browser used an OS picker, automation selected the native option directly. Physical devices, OS menus and speaker latency remain untested.

Rendered the entire cycle in both browser engines. The tempo changed from 94 to 104 to 82 BPM and returned to 94 after 8 minutes 18 seconds, with no silent 100 ms interval or clipping. Manual changes during playback also passed. At desktop defaults the complete home arrangements measured −30.7, −31.3 and −31.6 LUFS respectively. Compared the new action sounds in isolation and during play, including repeated gains and payments and a successful run followed by access. For damage, tags and runs stopped by ice, compared full stereo with mono filtered to 360 Hz–5 kHz. Each new cue carried more energy in that band with a lower overall peak.

The build, release history and language checks passed. A public guest account test reported a broken pipe during the first full suite. All 3,219 tests passed on a fresh run. Verified the served JavaScript and CSS against the local build.

## Match audio and Story narration · December 18, 2026

Compared the previous and new synth in Chromium at 48 kHz using the same action times, noise seed and desktop levels. Listened to the rezzed ice passage, boost and break, both outcomes, reduced motion and a run ending in an agenda steal. The full example measured −29.2 LUFS before and −28.8 LUFS after. The new mix peaked at −13.0 dBTP at default levels and −5.0 dBTP with both sliders at maximum.

Both seats passed all 68 [responsive configurations](CHECKS.md#responsive-ui-checks) in a live match with music enabled. Checked that the bass entered only after the Corp rezzed the approached ice. Rotated ordinary touch layouts with Fully break available. At Steady the Runner’s charge began with the animation. One crack was scheduled 513 or 656 ms into the animation, depending on which cards were visible. With Reduce motion the Corp's crack was immediate. Checked opposite match endings, natural chord decay and the end of the ice rhythm. Marking account tips as seen and waiting for the table to load before reloading resolved setup errors in the initial runs.

In Chromium and WebKit at 951×585, interrupting a Relaxed boost canceled the queued crack and Skip canceled the victory chord. Also checked Quick with music off at 667×320 and a Story loss at 382×618. On replay at 1440×900 and 594×368, checked Next at ½×, 1×, 2× and 4×, autoplay at 4×, Previous during the charge and scrubbing past the break in either direction. Forward steps scheduled a single crack within 35 ms of the flash. Previous canceled it and scrubbing stayed silent. Browser walkthroughs measured scheduling with muted output. Physical speaker and Bluetooth latency were untested.

Screened all 473 Story takes and compared the 48 edited narrator endings by ear. FFmpeg decoded identical samples up to the last 110–133 ms of each clip. Chromium and WebKit decoded both versions at equal lengths. Verified the browser build and all 48 revised audio files against the local server. The build, release history, 12-language checks and 3,219 automated tests passed.

## Interrupted game starts and admin browsing · December 17, 2026

All 68 [responsive layouts](CHECKS.md#responsive-ui-checks) passed the reconnect walkthrough in Chromium and WebKit. Opened and dismissed What’s new. Dropped the first outgoing Skirmish start, solo rematch and multiplayer room request, then let the browser reconnect. In all 204 interruptions the browser resent the same request and reached the intended board or named room. Checked the receipt, match count, initial position and room count in PostgreSQL. The conceded match remained finished.

The [admin directory walkthrough](tests/audit/adminPages.mjs) also passed all 68 layouts. Checked reports and closing a report, search, sorting, pagination, filters, replays, watching and leaving a live game, user history, bookmarked pages, navigation and focus. Nine WebKit runs hit the one-minute limit. They passed with a longer deadline and the same interaction checks.

Covered short landscape phones, every iPhone Duo size, rotation, safe areas, segmented screens and mixed mouse and touch input. Used local servers and emulated devices. Physical phones, screen readers and real cellular handoffs were untested.

The [replica tests](tests/server/replicas.test.ts) also disconnect during authorization, overlap retries on different replicas and remove a receipt after commit. A stalled [admin report query](tests/server/adminDirectory.test.ts) left another player free to move with the archive worker enabled and disabled. A separate restricted login on a disposable database verified migration 22, a guarded insert, expiry cleanup and duplicate rejection without update permission.

## Face-down ice swaps · December 17, 2026

All 68 [responsive layouts](CHECKS.md#responsive-ui-checks) passed the interaction checks in the bundled table and release notes fixtures. Swapped ice twice, using either the original copy or another card. Verified both Runner views hid the incoming card and neither highlighted it as the previous encounter. Prepared a priority pass, changed to Ask me and cancelled. Opened, read and dismissed the English release note. Covered short landscape, all iPhone Duo sizes, safe areas, rotation and both mixed-input modes. Mixed input passed after allowing the touch preview to settle before using the mouse.

On rotation to landscape, WebKit reported a ResizeObserver warning at 669×867, 669×902, 951×585, 951×620, 768×1024, 1024×768, 820×1180 and 1180×820. The same eight warnings reproduced with the previous engine. All controls remained reachable. Used projected game states and simulated input. Physical devices, screen readers and networked play were untested. Separate [engine regressions](tests/engine/corpCardsAudit.test.ts) compare the private choices, spectator view and prepared responses.

## Portrait opponent bar · December 17, 2026

Watched the Runner install from The Price and the Corp place advancement counters with Seamless Launch. On the previous client (cbbbfc0c), the waiting light and gap occupied 43 px before the player name. At 382×580 the name jumped from x=58 to x=15 when Respond appeared. The 76 px minimum left 23 px unused below the row. Both states now occupy 53.1 px, with the name at x=15. At 320×568 the waiting detail wraps and the 70.5 px bar glides down to 53.1 px. The tools stay in place. Respond and the changed activity fade in over 180 ms.

Checked immediate input from both seats across all 68 [responsive configurations](CHECKS.md#responsive-ui-checks) on 26502c02. Sampled the center and edges of Respond on the first animation frame after it became enabled. Sent a single pointer click or tap at the sampled center without waiting for the animation. All 136 moves registered once. At 320×480, also tested holding through the transition with a long player name and shortcut hints in English and all 12 translations. All 52 moves passed. Both shortcut buttons stayed reachable. The name can abbreviate when hints are on and the screen is short.

Repeated the matrix without interrupting the slide on a8f272b7. Across 42 stacked cases the name and log moved at most 0.35 px on the first frame. Settled sidebar and desktop geometry matched the previous client. Checked the shortcut guide in 64 additional seat and layout combinations. System and game reduced motion skipped the slide and fades.

Removing a temporary pile also shortened the counter row by 32 px. To preserve the crop and spacing, retain the visible grid's size container when the mat grows. Checked both sides of the 205 and 290 px container breakpoints. On d44fce5a at 320×568 and 382×580, card and label bounds changed by less than 0.02 px on the first frame. Installing 1 ms before the cut left less than 0.05 px between the original and outgoing labels. Background GPU Chrome composited the bar, grid and fades. The two installs still had 10 and 12 layout passes during setup. Neither had layout after the second of 23 layer updates.

Rotation, growth and shrink passed in Chromium and WebKit. The last revision (ecf8c933) keeps the status region mounted between pages. Rechecked the two filmed sizes and a Gachapon removal queued behind its offer in Chromium. The new page resets the held height. The production build, TypeScript, language and release checks and 408 UI and replay tests passed. Used emulated devices throughout. Physical phones and screen readers were untested.

## Stack trash exits and repeat reveals · December 17, 2026

The Price keeps the table grid intact until the reading interval ends, then cuts the displayed copies and sends the pieces to the Heap. At Steady speed four cards spend 2.00 s fully settled and finish landing about 3.75 s after the grid opens. On the first build (9d1ec031), 204 plays across all 68 [responsive configurations](CHECKS.md#responsive-ui-checks) exercised both seats, inspection, installs during the read and during the cut, and a group with no eligible install. Checked art, names, bounds, blade count, landing and cleanup. The chooser stays intact. A quick install leaves all four original printings in the opposing player's recap.

Repeated The Price and Ashen Epilogue across all 68 configurations in Chromium and WebKit with the new hand crop and shutter staging (446667b1). Checked 100 visible hand origins. The other 36 local hands were outside the mat. Compared 96 poses with the previous crop on desktop and phones in both orientations. The largest edge or artwork displacement was under 0.001 px. Retested the 951×585 hinge after the hand settled. A thin violet seam on fractional tile edges led to an extra pixel of clearance. Rechecked the final CSS (cbbbfc0c, unchanged JavaScript) on desktops, phones and hinged tablets in both engines. Other checks covered duplicates, one to three cards, quick and relaxed speeds, reduced motion, rotation, dismissal and taking a credit during the cut. Physical devices and screen readers were untested.

Replay autoplay previously skipped the impact and both sets of shutters on a completed game at double speed. Chromium and WebKit now finish the impact and all 14 shutter halves including a queued removal. An ordinary gain kept its usual pace. Checked 0.5× and 4×, reduced motion, pausing, manual seek, an open dialog and an intentionally stalled animation. At 2× the stalled page advanced within one poll of the 2,535 ms deadline. Tested wheel input with desktop WebKit and mobile Chromium. The production build, release history, all language checks and 408 UI and replay tests passed.

### Background Chrome comparisons

At 1440×900 and 2× scale in headless Chrome 149 on an M3 Max with Metal rasterization and compositing, rotated The Price, Gachapon and Ashen Epilogue across three fresh browser processes. Each stayed on one document through six matches. Counted newly requested card images, identical rewinds, a changed set and its repeat, and a new match with the original set. Count distinct compositor deliveries, including partials, through the first 500 ms after a snapshot. Exclude intervals spanning idle slots. Use 24.5 ms for a nominal 25 ms gap on the 120 Hz compositor. Offscreen frame intervals and receipt-to-board latency measure different things.

After each session's first reveal on 9d1ec031, 25 long intervals ended at the first updated board and 15 started after it. Of the latter, 13 began within 4 ms of the source card's flip. Hiding the grid left 13 long first-board gaps in 18 trials, compared with 12 in 18 when visible. One hidden-grid gap lasted 200 ms. The 242 ms visible Ashen outlier spent 5.9 ms of main-thread CPU and 0.06 ms on layout. A frame ending then spent 252 ms between drawing and swapping. The traces do not establish the cause of that wait.

Chrome repainted the animated clipping path of the hand-to-header flight. Compared it with sliding clipping edges in both orders. Across 20 identical repeats per version, the median mask paint count fell from 25 to 3 and the number of gaps near the flip from six to one. Median CPU in the first 500 ms of The Price fell from 72 to 58 ms. Ashen's CPU changed in opposite directions across the two experiments. Holding extra layers for the two faces did not prevent flip pauses. Staging the two violet edges outside each tile eliminated the closure pause in four Ashen trials. Both the original and a version holding the card layer alone paused in three of four.

On the final build (cbbbfc0c), 32 of 51 openings after first use had a gap of at least 24.5 ms. Of 34 such gaps, 27 ended at the first updated board, including all nine openings after changing the set. Seven came later, all 25 ms on Ashen. With familiar cards in a new match, three of nine openings paused at the first board and none afterward. The worst interval was 183 ms on a changed Gachapon set. In a control with the same extra 2.5 s pause before both new and repeated faces, all six trials in each group paused at first delivery. Seven separate, more detailed traces of The Price caught Chrome waiting for graphics commands to be scheduled for 137 ms with new cards and 29 ms with known cards and the grid hidden. Those waits do not identify a particular shader or prove that new artwork caused the gaps.

Two intervals ending with the first cut frame took 25–33 ms. Only one of 2,392 intervals while the pieces were moving exceeded 16.7 ms (16.74 ms). The median cut setup used 7.1 ms of main-thread CPU including 0.4 ms of layout. Across 17 warmed Ashen exits, four still had a 25 ms gap 28–35 ms into closure. Previously ten paused within 20 ms of the start and one later. The full builds also differ in unrelated lobby code. Use the alternating controls above to assess the individual optimizations.

## Public card sources and removals · December 17, 2026

The three-line Stack → Heap route came from a comparison viewer that made every SVG a block. In the previous game it stayed on one line at 1100×700, 390×844, 320×568 and 568×320. The new header keeps the route together and names the projected cause, including after the source leaves play. A nested trigger, a hidden cause, successive copies of the same source and a committed set-aside removal are covered by the [public group checks](tests/ui/publicPileBatches.test.ts).

The Price with four installable cards exposed a separate problem at 382×580. The source and credit balance covered the prompt and the last price fell below the fold. Checked the fitted chooser against the offer with only three legal installs. The four-choice version now shows all four prices in 140 geometry samples from both seats in Chromium and WebKit. Gachapon retains the original six cards through a quick shuffle, then shows the two removed cards. Local selections leave the opposing view unchanged. With reduced motion those pages stayed still for 3.62 s and 2.29 s at Steady speed, then cleared. Ashen Epilogue stayed still for 3.29 s.

The six public-group walkthroughs passed on all 68 [responsive layouts](CHECKS.md#responsive-ui-checks) across development builds and targeted reruns, including short landscape, every iPhone Duo size, fold and safe-area overrides and mixed input. On the final build, compared the same Price install with the grid visible and dismissed on all 68 layouts. The visible group kept its source and pulsed the Heap. Dismissing it restored the full landing. Repeated the selection and dismissal cases with reduced motion. WebKit initially timed out when the test reused authenticated pages for different matches. Fresh sessions with a match-feed readiness check passed, as did a Chromium tablet that missed the first Deep Dive update. Physical phones and screen readers were untested. The local build, release history, language checks and 407 UI and replay tests passed.

### Investigating long frame intervals

Inspected the individual frame reports from the [earlier public group trials](#public-groups--december-17-2026). The two 25 ms gaps ended at the first changed install frame, 31.9 and 33.2 ms after receiving the update. Each used 7–8 ms of main-thread CPU and had no dropped slot. A source already in motion could pause during that interval. The newly installed card had yet to appear.

The 125 ms Gachapon fade gap lost 12 slots. Chrome spent 117 ms between draw and swap. Delaying the action by 800 ms separated the fade from three decision-panel repaints 180 ms apart, one at the end of each waiting dot's animation. Keeping the dots at their neutral final opacity eliminated all six panel repaints and associated raster tasks across two offsets. Three 5×5 layers persist while the prompt is up. Neither version drew idle frames after the pulse. Rejected holding the group slightly translucent throughout, which saved no render-pass work. A separate diagnostic spent 42.8 ms waiting to schedule graphics commands during a fade with no panel repaint. The source of the original long GPU wait is still uncertain.

In headless Chrome 149 on an M3 Max with Metal rasterization and GPU compositing, compared the old grid with the new header, dots and shutters in both orders at 1440×900. Played one first sequence and two rewinds on each tab. In the Gachapon and Price fades, 0/351 intervals before and 0/355 after exceeded 16.7 ms. The new two-card Gachapon shutter missed 0/261 on desktop and 0/82 at 667×320. Ashen Epilogue's five-card shutter missed 1/47 on first use (25 ms) and 0/85 across two repeats. Two of 211 repeat Gachapon install intervals exceeded 16.7 ms, both before the new board appeared. Offscreen intervals exclude idle slots and are separate from the latency of a move.

Moving the source caption into the grid initially started The Price's own trip to the Heap alongside the install. In six desktop trials per build, that added three layouts and three paints to the first board update. Compared the old caption, new header with the full flight and new header with only the Heap pulse in both orders. When the same play and destination stay visible in the grid, the pulse removes 72–73 source-flight paints per install. Through the first board update layouts fell from nine to seven and paints from ten to seven. Median main-thread CPU in the first 100 ms of repeat installs fell from 30.2 to 22.8 ms. No intervals exceeded budget in the final install windows (0/229). Receipt to presentation was 36.7 ms first and 28.6 ms warmed, compared with 27.5 and 30.2 ms with the old caption. Two samples per condition and variable host load limit timing claims.

Repeated Gachapon on the shipping client (`700c90b3`) once fresh and twice warmed. All 171 install, 104 offer-fade and 138 shutter intervals met the 16.7 ms budget. Two 25 ms intervals fell at the start of the offer. The first Price opening had a 50 ms gap, including 44.9 ms between draw and swap. Across the two effects on this exact client, no intervals exceeded budget during the first 500 ms of an install (0/400) or during offer fade-out (0/216). At 667×320 the pulse consistently saved three layouts and three paints. The first warmed install was slower with the pulse (51.9 vs 35.1 ms), but its update arrived much later in the preceding reveal. Reversing build order gave 39.2 vs 44.0 ms. These samples support less work, with no clear phone latency improvement.

### Breaker prices and font lookup

The bundled fonts lack the up and right arrows. At a paid break with two eligible breakers Chrome used Lucida Grande for three up arrows. A global font override changed glyphs and spacing. In another trial, SVG arrows triggered a compact layout intended for noncredit costs and hid the total. Rejected both. The boost legend, tooltip and price now draw the arrow in CSS and keep the accessible label. Ordinary draws, installs and a single-breaker encounter on the sampled roomy board didn't show the offending glyph.

Alternated clients in four pairs of fresh sessions in background Chrome with Metal. Ran HQ against Pharos with Cleaver and Marjanah, paid to break, rewound and repeated twice. Median layout CPU from the first encounter update to the board layer fell from 15.6 to 3.7 ms. Median time to presentation fell from 75.9 to 58.8 ms. Layout saved 0.35 and 0.55 ms in the two repeats by median paired difference. In the first 100 ms of each encounter, intervals over 16.7 ms went from 4/35 to 3/37 on first use and 0/78 to 2/77 warmed, with no dropped slots. The first quote opened earlier in every pair. Frame cadence, startup and subsequent payments showed no consistent gain.

Opened price help and paid for a break on all 68 layouts. Repeated with mixed credit and counter costs and a German, French, Japanese or Russian label per layout. Six cases folded the legend into its info button. In the first 1440×900 check, a quote was sampled before the existing 180 ms panel entrance had brought it into view. The same motion occurred on both clients and the interaction passed on retry. Verified the price and arrow in both light and dark forced colors. First discard selections with and without keyboard hints each took under 1 ms of layout on the sampled desktop.

## Public groups · December 17, 2026

Exercised Gachapon, The Price, The Wizard’s Chest, Deep Dive and Ashen Epilogue from both seats in local matches. Compared the art, order and duplicate copies to the public cards in the game. Opened an ineligible card for inspection, returned to the board and reopened the chooser. Checked the install costs and next decision, the opponent’s view during private selections, the final piles, paging and dismissal. The [receipt tests](tests/ui/publicPileBatches.test.ts) also cover private R&D looks, nested reactions, immediately reshuffled cards and compact replay round trips.

All 68 [responsive layouts](CHECKS.md#responsive-ui-checks) passed across development builds and reruns of affected cases. WebKit originally hid the install cost below the fold at 951×585, 951×620, 720×540 and 1280×600. All four passed the interaction walkthrough again after simplifying the height query. The final arrow passed 140 geometry samples for The Price. Checked French and German long titles in Chromium at 15 compact and hinged sizes. Checked stationary pages and natural cleanup with reduced motion in both engines at 320×568 and 568×320. At Steady speed Deep Dive showed six cards for 3.62 s and two for 2.29 s. Physical phones and screen readers were untested.

Stargate passed separately on all 68 layouts with the final client. The Runner can select during the chooser flip. The Corp sees the public R&D cards, then a separate faceup trash upon confirmation. The breach trail now passes behind the grid.

In background Chrome for Testing 149 on an M3 Max with hardware compositing and Metal rasterization, compared the previous client with the grid in both orders at 1440×900. Used a fresh offer followed by a warmed offer and quick install for each seat and each of Gachapon and The Price. In the first half-second after a warmed offer, active frame intervals over 16.7 ms went from 3/402 to 0/398. On install they went from 1/438 to 2/435. The two long gaps were 25 ms. Chrome composited the deal and cut animations. Neither build painted during the sampled reading pause. The first-use trials had more dropped slots with the grid. Occasional partial frames remain. Headless delivery intervals exclude idle time and do not measure a physical display.

Repeated the desktop Corp Gachapon and Runner Price cases after adjusting the grid and the source caption. Warm openings had 0/99 intervals over budget and installs had 0/106. A 125 ms gap during the earlier Gachapon fade did not repeat. Chrome spent 117 ms between draw and swap, with no layout or paint in the renderer. At 667×320 the slower Runner install from the first Price trial did not repeat when the build order was reversed. The time from update to first changed frame varied across sessions.

The Price repeatedly took longer on first use. The caption font lacks U+2192. Compared a text arrow between Stack and Heap with the existing SVG arrow in the final build, reversing build order for the second pair. From receipt of the update through the first changed board layer, layout CPU fell from 14.5–14.9 to 1.7–2.1 ms as Corp and from 16.0–16.5 to 3.5–4.0 ms as Runner. The number of layout passes stayed at six and eight respectively.

## Interrupted moves and write diagnostics · December 16, 2026

All 68 [responsive layouts](CHECKS.md#responsive-ui-checks) passed with reduced motion, including short landscape phones, every iPhone Duo size, fold and safe-area overrides, and both mixed-input modes. In the local game, opened and read What’s new, dropped an opening-hand decision before delivery, reconnected and verified one saved decision. Held an off-turn concession until the opponent took a credit and verified one result. Dropped a Heist abandonment and verified the reconnect ended the attempt. WebKit timed out loading the home page at 540×720 and 720×540 during the initial run. Both passed the same walkthrough on rerun. Used disposable PostgreSQL schemas and simulated socket interruptions. Physical devices and screen readers were untested.

The [restart test](tests/server/databaseRestart.test.ts) interrupted PostgreSQL after the board write and before the receipt insert. The recovered move committed once. The [replica tests](tests/server/replicas.test.ts) covered concurrent recovery, receipt eviction and an off-turn setting that leaves the revision unchanged. The [telemetry test](tests/server/gameTelemetry.test.ts) delayed commit by 600 ms with a deferred trigger. The observer reported the PostgreSQL wait as `Timeout` / `PgSleep` and the write succeeded. The [tracing tests](tests/server/tracing.test.ts) exercised recovery and rejection sampling with the ordinary queue full.

## Flat foldable review · December 18, 2026

The goal was to review every major part of the app on an unfolded screen. Keep frequent actions near the preferred lower corner, use the space above them for play and reading, and preserve the player's place when the window crosses square or folds down.

- The match walkthrough passed 252 cases across both seats. These included all 80 regular configurations, both hand choices on continuous squares, the 4:5 and 5:4 limits, windows from 560×560 to 1080×1080, and additional safe areas and hinges. Tried keyboard selection, choosing a server across a cover-screen resize, Back, taking a credit and undo. At 660×659 the board grew from 411 to 647 CSS pixels wide. It now has the same width at 660×660.
- At the six new sizes in both browsers, played introductory and breaker lessons, paid with restricted credits, made secret and trace bids, and discarded from both seats. The discard check caught a reversed row still aligned to the right. Both browsers passed after fixing its alignment. Also tried animated draws with the board scrolled, card search during an encounter and all nine lessons on sample sizes. Long decisions and crowded boards can still scroll. The full log opens from the match controls.
- Settings, Home, Skirmish, campaign dialogue and briefing, Safehouse, Heist entry, the public guides and Deck workshop passed walkthroughs across the 80 configurations. Checked translated labels and help, launches, deck quantities, search, list and gallery, card inspection and keeping the active pane when folding. Both regular and illustrated results passed all 80. Checked Skip and Rematch with motion enabled in both browsers.
- At the six new sizes checked public and full-information viewing, multiplayer results, final boards and replay with both hand settings. Checked perspectives, stepping, seeking, speed, log, sharing and returning to the result. At 600×600 the public controls and replay panel each freed 49 pixels of board height.
- Reviewed puzzles and their editors, lobby and room setup, chat, player profiles, privacy, personalization, achievements, history, guest account forms, Field guide, report drafts and admin pages. Kept Ready after room disclosures and left text, cards, seats and score order unchanged.

The walkthroughs used emulated input, development builds and disposable matches. Retried interrupted loads, mismatched asset versions and taps inside the repeat guard. The production build, type and language checks and release history passed. Verified the served scripts and styles and repeated guest setup, hand persistence and a match resize in both browsers on port 4310. Physical thumb reach, native pickers, on-screen keyboards, screen readers, external sign-in and every story or card branch remain unverified.

### Compact Run labels

Clicking or tapping Run, clicking or tapping the open area of HQ and pressing Enter on its name each started exactly one run across the 80 configurations. Three Chromium windows 320px tall passed on retry after scrolling settled. Repeated the tap outside the label in a live match on the rebuilt client.

Tried both hands at the six flat sizes. The plain English tab measured 41×24 CSS pixels with 13px text. Checked paid runs, cost and warning tips, prohibited runs and card inspection. Opening help or inspecting ice did not start a run. Input was emulated.

### Shared ability buttons, match controls and board gestures

Checked the table with English and all 12 language packs at the 80 browser and input configurations below. The 1,040 combinations covered the Match or Menu entry point, Settings, server and rig labels, ability layout, boost math, partial breaks, damage warnings and turn order. Checked both hands on square screens. Narrow Japanese choices needed the full width below the title and art. Reserving space for the full break price kept translated tiles in place when the selection changed.

In English, exercised inspection without spending, selecting and clearing subroutines, paying with a specific copy, inspecting ice and server names, running from the rest of the server, and moving rig cards and groups to existing and new rows with a live preview. Tried dragging, tapping and keyboard reordering, resolving one trigger, using and repeating the displayed order, stopping for a choice and scrolling long lists. Checked Match and Settings navigation, focus and shortcuts without sending reports or conceding. The Chromium drag checks included emulated touch. WebKit drags used a mouse.

Separate checks covered prepared responses, card modes and multiple access tools with different counters. Checked early answers, optional draws and rapid inputs on desktop, portrait and short landscape phones. The localized table checks used game projections and recorded command keys. Selected interaction checks also applied moves in real matches. Coverage is representative of ability types. Physical devices, screen readers, every card combination and a human translation review remain untested.

### Shared card headings, numbered artwork and effect order

Exercised representative decisions in English and all 12 language packs across the 80 Chromium and WebKit configurations below, including every Duo size, short landscape phones and both hands on the six flat squares. Checked the inspection and action targets, accessible copy numbers, costs, wrapping and scrolling. Covered multi-effect cards, early and optional answers, prepared responses, damage prevention, access tools, turn-start triggers, blocked abilities and mixed breaker payments. Separate installed copies stayed selectable. Inspecting a heading or numbered portrait sent no move.

At 264px wide the four-breaker grid went from 146px to 108px in English and 146px to 127px in Japanese. Long Russian prices still needed the previous height. Selecting a partial break kept the buttons in place and the full boost calculation readable. On the 660×660 Japanese table, the first Red Level Clearance decision went from 386px to 244px in Chromium. Both steps and the tagged Planogram choices fit at that size in both browsers. Some translations still scroll at 600×600. Planogram used 30px less height on the Japanese square and 10px more on the 390×844 English phone.

Tapping an effect on tagged Planogram committed both in the chosen order by default. Switching to one, inspecting and reconnecting preserved the choice. Checked all four original move keys and the ordinary untagged pair. A game test interrupted each applicable order with an optional draw. In the browser checks, rapid taps at the same coordinates could hit the existing double-click guard. Separating fixtures and pausing after linking ice allowed the early response and hosted-card run checks to complete.

Most language checks rendered game projections and recorded commands. Also exercised emulated taps, mouse and keyboard input, and applied moves in live prevention and hosted-card sequences. Physical devices, screen readers, every possible card combination and human translation review remain untested.

### Answers to card prompts and written ability costs

Inspected 125 distinct combinations of question source and answer modes in the engine, ruling and UI tests. Conduit, optional draws, bypasses and named penalties keep their answers together. Finishing a multi-effect choice stays separate. The Conduit and Malandragem regressions exercise both taking and declining offers and check the resulting counters.

Checked ten decisions across the 80 Chromium and WebKit configurations below, plus both hands on the six square sizes in both browsers. All 13 languages passed the layout checks. Included access replacement, optional draws, an early answer, damage prevention from ice and an asset, both seats of a penalty choice and two cases where only declining was legal. Verified equal, centered Yes and No buttons, full rows for named outcomes and the explicit lethal warning. In English, inspected the heading without answering, clicked or tapped the decline and dispatched the affirmative answer. In Chromium, Conduit's panel went from 199px to 153px at 390×844 in English and from 256px to 206px at 660×660 in Japanese.

Checked bypass, skip and permanent removal options, multi-effect completion, damage payments, duplicate payouts, breaker quotes and a mid-run install across the layouts and languages. In the 1440×900 English encounter, Arissana’s button went from 159px to 92px. It also fit in 92px below two breakers. The install cost and trash condition remained visible. Checked inspection, Escape, resizing and dispatch. With 5₡ available, opening the program picker spent nothing. Gauss instead spent the quoted 2₡ for strength and 1₡ to break.

After balancing Japanese names, checked the four-breaker grid at full and partial prices. At 768×1024 and 1280×720 the bounds of Propeller’s price text extended less than 2px into the portrait. Inspected both prices in screenshots from both browsers. The visible digits and symbols cleared the artwork. Some long translations still scroll. Language sweeps used projected positions and recorded commands. Physical devices, screen readers, every possible card interaction and independent translation review remain untested.

### Simultaneous abilities, access costs and mixed ability rows

Checked local engine decisions in the table across all 80 Chromium and WebKit configurations in [Responsive UI checks](CHECKS.md#responsive-ui-checks), including every Duo size, short landscape, hinges, safe areas and both desktop pointer profiles. Used English and all 12 translations. These were browser emulations. Physical devices and screen readers were not tested.

- Tested scoring, encounter and batch triggers. Moved numbers, submitted the displayed keys, and checked copy and target labels in every language. In English, dragged, tapped, moved with the keyboard, inspected the art, resolved individual triggers, skipped matching copies and stopped a plan during a nested choice. The inspector close timed out once on Chromium at 385 × 609. Both engines passed the repeated Duo check. Replayed successive turn starts at widths of 1440, 390 and 568.
- Checked ten access cases on both hand settings. In English, opened cost explanations, dismissed them, left the card and paid through normal and alternate routes. Rechecked localized costs and tooltip bounds on short portrait, landscape and hinged screens using the server’s masked card IDs. Automatic tests cover privacy at HQ and R&D, restored orders, distinct targets, new triggers and separate payments.
- Checked lone commands, selected abilities, full card inspection and install/expend decisions. Costs and warnings remain visible. Checked ten mixed menus across the 80 configurations and 12 additional mirrored layouts. Choices stayed reachable and kept their keys. Selecting subroutines updated the math without rearranging the breakers. Keyboard focus followed the same breaker when the menu rearranged. Different font metrics can change which offers pair up.
- The regular rendered-panel check covers two scoring triggers, mixed payouts and an unaffordable steal. It checks order controls, access to the explanation and the legal move keys. Width, wrapping and touch behavior still need browser checks.

### Action panel performance and target stability

Compared `452b67cb` (before the UI series), `4640f7b7` (mixed rows) and targeted fixes. The [live Chrome benchmark](bench/play.mjs) runs from the server body because the heading now opens Inspect. `PERF_ACTION=breaker` prices six changes to a subset of Pharos with three eligible breakers, pays and verifies which subroutines broke. Run with `PERF_BUSY=1` and repeat with `PERF_PHONE=1`. Look for zero `gridRefits` on these picks. `restyled` counts element visits and `restylesOver400` counts large passes. These diagnostics are opt-in. The regular checks don't gate wall-clock latency or frame delivery.

- In forward and reverse order, measured 192 warmed picks per build in English, Japanese and German on desktop, portrait, square and short landscape. The median synchronous click through the first microtask went from 1.5 to 5.9 to 1.6 ms. In 32 separate traced picks per build the number of forced layouts went from zero to two to zero. Full-price reserves now keep their fit while the subtotal changes. Changing the price under the same key, changing language or width and adding a warning still changed the fit when needed. Mounting the entire table with three or four offers still took 16.1 ms versus 14.1 ms just before the mixed grid.
- A container query checking the whole table for shared choices made even unrelated tally and log updates recalculate styles across the board. Scope such checks to the panel or arena, and exclude the handheld styles outside their supported viewports. In the first desktop and phone trials with an install, three runs and two stops each, recalculations affecting over 400 elements went from zero to 95 to zero. Back from inspection already had large recalculations before this work.
- Headless Chrome for Testing 149 on M3 Max with Metal rasterization, compositing and GPU trails. Used a live game with eight servers, 24 ice and eight installed Runner cards at 1482×861 (2×) and touch 390×844 (3×). Alternated five fresh tabs per layout and build, including no install and installs 225 ms or 1600 ms before the first or second run. With the scoped selectors, median renderer CPU from the confirmation callback through the layer update on repeat encounters went from 18.9 to 18.3 ms on desktop and 18.1 to 17.5 ms on touch. Neither build had a delivery interval over 16.7 ms on these repeats. The first encounter took 38.8 → 38.2 ms and 28.3 → 31.3 ms respectively. Also checked SVG fallback, Inspect and Back, hand hover, opponent plays, damage and public discards. Host load varied and some presentations stalled. These are offscreen compositor timings.
- After adding the viewport guards, compared six rapid triples per desktop action and build. Median time to the third confirmed update was 50.6 ms in both builds for payouts and 48.9 → 49.6 ms for advances. All 24 triples completed. There were two 25 ms intervals after the fixes. Payouts rendered the same number of card tiles as before, and warmed hover caused no card renders or layouts.
- Retested five fresh desktop and three touch encounters per build with the guards and target fixes. First update CPU was 30.4 → 33.6 ms and 30.9 → 28.6 ms respectively. Repeats were 17.8 → 18.9 ms and 17.3 → 17.0 ms. Neither repeats nor stops dropped frames or exceeded 16.7 ms between active deliveries. Stop click CPU rose by about 0.8 ms. Eight additional desktop pairs isolated first-install CPU at 22.35 → 22.79 ms, with identical card render counts. One 100 ms desktop discard interval under heavy host load didn't repeat. Maximum intervals in the lighter discard and damage recap retests were 25 ms in both versions.
- Stale row positions after a cold font load could move a server under the second tap. Checked 552 fixed-position presses in 184 cold sessions across both browsers and hands. The fonts changed the rig height in 22 cases. Repeated the payouts in three fresh local matches on the emulated phone. Slow drags to the center of New row, leaving the target, Escape and saved order passed on all 80 layouts. The row preview now retains its original screen edge as it moves. WebKit used mouse drags. Native touch scrolling can still take precedence over an ambiguous single-card drag.
- WebKit sometimes retained a half-width choice's height when it expanded to a row after resizing. Using a flex column only during measurement cleared that height. All 120 Japanese square comparisons matched the intended geometry. Rechecked 11 real decisions in all 13 languages across all 80 responsive configurations plus 12 mirrored square cases. All 13,156 passed, including fresh payment keys on reused buttons, boost prices, inspection and tagged Planogram's Both and One controls. The final grid still forced zero layouts per pick. On the local production build the breaker benchmark recorded zero refits on all 12 changes. [Rapid actions](tests/audit/rapidActions.mjs) passed on all 80 configurations with separate paid moves, Undo and stopping before Score. No physical devices or screen readers were tested.

### Decision panels, prevention and turn-start payouts

Reviewed 311 projected decision panels from the gameplay and UI tests for differences in button alignment and typography. A plain command keeps the same alignment in a tooltip and beside a shortcut. A warning such as **Jack out** and a primary command such as **Approach HQ** retain distinct emphasis. Card offers keep their own layout for the art, effect, cost and consequences.

- Walked 669 definitions and sampled 146 offers across all 117 cards with printed activations. The shorter clauses affected 86 cards. Checked those offers in 13 languages at seven widths from 100px to 354px in Chromium and WebKit. No horizontal clipping or missing arguments. A few labels needed one more line at some widths.
- Across the 80 responsive configurations below, including short landscape phones, every iPhone Duo layout, segmented screens, safe areas and mixed inputs, checked active, prepared and unavailable offers. Tested selecting a mid-run install, reading the card, paying, and breaking with the boost and break amounts visible. An inspected card supplies its own heading even for one activation.
- Checked eight turn and movement decisions in all 80 configurations, with an extra pass for the other hand on square screens. Tested **Start turn** and **Keep my pass** by tap and shortcut. Only the latter saved a pass. Tested canceling it, planning and canceling an action, ending the turn, continuing and jacking out. Rechecked nine profiles after using the visible shortcut to decide whether a command stands alone.
- Checked both seats at damage decisions. Tested using or declining Prāna Condenser and AirbladeX on the same hit, spending the final counter, and paying or taking damage from Mr. Hendrik and Measured Response. The gameplay checks compare the offers with the resulting balances, card zones and damage. Tested full, partial and lethal damage and the run-ending risk with hidden cards. Only the Runner gets a prediction from the contents of the grip.
- Expanded completed ice, inspected its source and prevention, continued the run and checked the full match log. In the 264px Runner panel, the example fell from 331px to 221px high in English and from 432px to 243px in Japanese. Live and nested subroutines stay open.
- Tested ordering by tap, drag and keyboard, collecting fixed payouts and resolving a single trigger. Two copies of Daily Casts paid out together while a third copy that would trash itself stayed in the queue. Also exercised the 16-ability sequence.

All 13 languages were included in the layout checks. Input checks used emulated touch, mouse and keyboard. These runs do not cover physical devices, screen readers, native-speaker review or every possible board state.

### Checking shared decision controls

- `npm run check` [renders game decisions in Node](tests/checkDecisionPanel.ts). It checks action keys, source inspection, common button classes, warning and primary roles, pass and planning shortcuts, selection and quoted prices. It rejects unexpected inline styles and class names on these actions. The fixtures cover both a numbered prevention menu and a confirmation with a prevention benefit. The renderer does not load stylesheets or test pointer input.
- During the build, [the gameplay audit](tests/auditGameplay.ts) checks the source ID and copy for projected card activations, access tools and triggers in the rules tests. It also checks the prevention terms. Add a rendered fixture when a new decision takes a different route to the panel.
- With Playwright set up, run `node --experimental-strip-types tests/audit/browser.mjs --sequences` from `game`. The [walkthrough](tests/audit/browserSequences.mjs) compares ordinary and remembered passes and planning controls in the browser, including alignment, typography, colors and minimum target height. It checks which pass is saved. Opening and canceling a plan cannot submit a move. The browser checks run separately from `npm run check`.

Checked both players’ encounter panels with one and several subroutines. The Runner can select row 1 or tap the same breaker directly. With Gauss against Palisade, both routes spent 2₡ for strength plus 1₡ to break. An extra row index was rejected. Also checked credit, counter, grip and self-trash costs, read-only instructions, the resolving damage source and completed results.

The first build with the source audit caught an agenda expended from HQ. Its action identified the copy without naming the card. The panel now looks up the copy in the acting seat’s visible hand. The rendered check expends one of two copies, verifies its inspector and confirms the other stays in HQ. In isolated checks, replacing the shared ability class, removing inspection or removing a pass shortcut failed the Node check. Reintroducing the left-aligned pass and the mint shortcut failed the browser walkthrough.

Across the 80 responsive configurations and all 13 languages, checked the start and movement controls, both players’ single and multiple subroutine views and the waiting seat’s public damage summary. The 390px Palisade panel with two break options grew from 266px to 298px to fit the selectable row and help. The waiting seat’s Diviner panel fell from 287px to 242px with one inspectable heading. Audrey v2’s written strength cost now wraps without losing the grip symbol. The single and multiple subroutine sweep passed 16,744 cases, including inspection, boost-only offers and the grip payment dialog. Three expend decisions passed 6,240 checks, including costs and inspection of a blocked ability. The full browser walkthrough passed on desktop, portrait and short landscape. The example review covered 96 prompts at 390×844, 660×660 and 1440×900. It shows scrollable panels in full. Tests used simulated inputs. Physical devices, assistive technology and every possible combination of cards remain outside this coverage.

### Landscape and unfolded Duo matches

Reviewed live play on continuous and segmented screens alongside the grouped card choices from `b5bcbae7`. Kept that change's decision height rules. The choice of hand now also positions live controls on landscape phones and larger inner screens. In the Japanese example on the 951×585 book fold and 669×867 tabletop fold, the board gained 143 CSS pixels of visible height. On the tall continuous Duo a six-card hand fits without sideways scrolling.

- Across the 80 configurations and eight additional inner sizes, 320 seat walkthroughs passed. Used the keyboard to choose ice, installed into a new server, gained a credit and ran HQ. Resized through the cover screen with an install pending. Repeated 60 affected seat checks after adjusting widths. Tried the picker, its help, rotation, reload and both highlights across the regular matrix. Checked translated settings and instructions in all 12 languages on sample sizes.
- Walked through Japanese Red Level Clearance, source inspection, hand jumps and basic actions in 76 short landscape cases. At 594×368 in WebKit, the decision needed 79 fewer pixels of scrolling. At 600×600, a second toolbar row clipped the last choice in WebKit. After giving the controls 16 more pixels of width, the heading and all four choices fit in both browsers. Repeated the Japanese decision on six reported folds with both hands. Also tested expanded player details, objectives, opening the full log, trace bids, inspecting ice and discards. Rechecked hinges after screenshot capture reset an emulated display feature.
- Tried guided lessons on short phones, continuous inner screens and reported hinges. Checked both hands on off-center 30px hinges. On the rebuilt client, opened the log from recent moves, gained a credit and tapped HQ outside Run. The build, language checks and release history passed. Verified the local server returns the rebuilt scripts and styles.

These were browser simulations. Long prompts, crowded boards and secondary tools on 320px-tall phones may require scrolling. Physical reach, native pickers, screen readers and every card or lesson branch remain unverified.

Repeated the Japanese two-effect decision in 128 walks across the regular matrix after giving the three central servers the vacant space above the hand. At all six square and near-square sizes, verified all three names and all four choices were visible with either hand, then checked the board returned to full width. Tried 12 more paired-effect choices in Chromium with and without a remote. Boards with remotes keep the full row. The rebuilt scripts and styles matched the local server.

## Shared printings in new matches · December 19, 2026

- The earlier picker checks below predate locking artwork at Ready or the solo deal. Confirmed the picker and gallery are editable before play. After Ready, the inspector retains the printing, artist, zoom and current localized rules without an edit control.
- Ran the picker, inspector, gallery, full and compact match logs and history portraits across 80 emulated layouts in all 13 languages. Covered conflicting viewer preferences, previously revealed cards, old recordings, keyboard and touch, zoom, help, rotation, draft changes and reset. The geometry checks used fixtures. Checked actual images separately on desktop, short landscape, square and portrait screens.
- Tested a built multiplayer room in Chromium and WebKit with two accounts and a public spectator. Changed a profile after Ready, reloaded the room, started the game, inspected both identities, checked hover and replay, and confirmed the Japanese phone used localized faces. In a separate match, neither the Corp nor the spectator saw a hidden Sure Gamble printing. Playing it showed the Runner’s selection in the heap in English and Japanese.
- The server and replay tests checked hidden hands and ice, side swaps, consent, decklist access, guessed names, rewinds, rematches, invalid codes, anonymous solo play, replay imports and exports, and compatibility with older clients. Live views retain disclosed art only within the same seat, viewing permissions and branch.

Physical devices and screen readers were not tested. The live matches used sample layouts and languages. The full matrix used emulated component fixtures.

## Pool artwork and print selection · December 19, 2026

- The printing tests checked every eligible design against 93 archived pools with and without their lists. They exercised independent Corp and Runner formats, mixed decks, explicit pins (including the usual printing), invalid codes and hidden cards in 13 languages. Profile and network tests covered guest transfer, per-card sync, older clients and preservation of both format IDs in exported playback.
- Compared the index with the supplied archive and rendered all 3,234 added or corrected localized faces. Reviewed original frame masks, numeric badges, names, rules and captions. Each of Matryoshka’s six versions has a distinct localized caption. Historical flavor text is omitted where no matching translation is available. Many scanned illustrations are only 300 pixels wide.
- Exercised the shared inspector, zoom, changing a choice and returning to **Follow card pool** across the 80 configurations below in all 13 languages. Repeated for six versions of one printing. Tested Personalize search in both languages, the pinned filter, every gallery row’s bounds, save, cancel, the unsaved changes prompt and independent guest tabs. Ran 160 additional pointer, touch and keyboard walks with rotating languages. Checked rotation, focus restoration, entry animations and reduced motion.
- Used component fixtures for the full matrix. The gallery geometry sweep suppressed image downloads. Checked loaded images separately on desktop, portrait, short landscape and square layouts. In both browsers a built Skirmish with different pools showed Core Sure Gamble in the hand, hover preview, inspector and replay. Pinning Gateway survived a reload. Clearing the pin restored Core. Also verified the workshop and the staged animation preview with a signed-in test player.

The checks used emulated screens and input devices. Physical devices and screen readers were not tested. Short windows may scroll for longer lists. The original printing remains fixed in annotated lesson diagrams. Replay files without edition IDs default to the catalog printing.

## Opponent alerts on phones · December 17, 2026

- Walked through phone Settings, the one-time room tip, iOS Home Screen instructions, permission denial and opt-in on the 68 Chromium and WebKit layouts above. Checked the separate **Enable sound** button in the lobby and waiting room with silent audio output. It never asked for push permission.
- Disconnected a host, checked **Mobile** in the lobby and room, joined from a second account and followed the alert back to the seat. Three Chromium disconnect timeouts passed on isolated reruns. Disabled alerts and checked that the disconnected host became **Offline** and the open room moved to **Show inactive**. In both browsers, an aged public seat moved out of the default list at the first minute tick after 12 hours. The [listing tests](tests/ui/lobbyActivity.test.ts) check the exact 12-hour boundary.
- Checked all 12 translations at 320×568 and 568×320 in both engines. Tested blocked browser storage, permission changes and signing into another account during a permission request at 390×844 and 568×320.
- Registered the real notification worker. Intercepted the push service request, verified the signature and decrypted the message. In Chromium, injected the message and checked the notification address and click handler. Checked a private room, an already started game, a different account and password sign-in. Once a host has left, a fresh launch or a tab with the latest directory falls back to the lobby. A tap in the same tab during a simultaneous departure on another device can open the known room as a viewer before the new directory arrives. The [server tests](tests/server/joinPush.test.ts) cover duplicate joins, private listings, revoked sign-ins and expired devices.
- Device permissions, push providers and notification taps were simulated. No physical phone, OS notification, background delivery or screen reader was tested. See the [production verification steps](SECURITY.md) for the live delivery check.

## Public open seats and host activity · December 17, 2026

- Checked a second player's lobby on all 68 emulated layouts above. A connected host's vacancy was visible after 11 idle hours and hidden after 13. Using Home or Decks restored the listing. Joining while the host was typing preserved their search and focus. Checked **Return to room**, leaving a seat, disconnecting, reconnecting and rotation.
- Checked that an untouched waiting-room tab, hidden or synthetic input, and spectator activity did not renew the open seat. Private rooms, full rooms and started games kept their own clocks. Checked restricted viewing and all 12 translations at 320×568 and 568×320 in Chromium and WebKit.
- Used disposable accounts, aged timestamps and accelerated browser clocks. The [listing tests](tests/ui/lobbyActivity.test.ts) also check the exact 12-hour boundary. Physical devices, screen readers and a 12-hour browser session were not tested.

## End-of-turn discard spread · December 17, 2026

See the [discard report](bench/discard-results.md) for both opponent views, the responsive matrix and measurements from background Chrome. When checking this interaction, watch the card through the midpoint of its flip and try starting the next turn while the cards are on screen. The Runner’s cards should show readable names. HQ discards must stay anonymous, including in announcements and replay.

On short layouts, watch both players’ counters until the last card reaches the pile. A spread can fit at rest and still cover the credits on its way to Archives. The [follow-up measurements](bench/discard-mount.md) include these checks and correct the original CPU comparison.

[Check a hand resize during Gachapon](bench/gachapon.md) to catch board-wide style recalculation. Compare the two seats before opening Set aside as Corp. The install prompt, the automatic animation and inspecting the pile each show different subsets of the public cards.

## Connecting screen and public guides · December 17, 2026

Walked through all 68 [responsive layouts](CHECKS.md#responsive-ui-checks) in Chromium and WebKit, including short landscape phones, all ten iPhone Duo sizes, fold and safe-area overrides and both mixed-input modes. Held the initial connection and the lobby response separately. Checked that the guide links disappear when the game is ready and that the original mode buttons still work. Followed each link, reloaded the guide, opened lessons, Skirmish setup or the multiplayer sign-in prompt, went Back and used the wordmark to return home.

Checked the guest notice with registration disabled and with registration simulated. Measured footer text and icon bounds while connecting, after connecting and with a mode selected. Opened Deck workshop, Match history and Learn to play. At 568×320 the original notice crowded the footer. With the shorter notice and wrapping fix, the first two labels stayed over 17 px apart in both browsers. The first walkthrough looked for a mobile-only workshop control on wide screens. The corrected walkthrough checked the editor and its URL.

With a signed-in test account at 390×844 and 1366×768 in both browsers, opened all three destinations, used Back and Forward and confirmed the guest notice was absent. Rotated the phone with each guide and the lesson picker open. During rapid navigation WebKit reported an interrupted profile request. Waiting for the account recheck to finish before navigating confirmed successful responses and the correct destinations.

In Chromium, checked the homepage and three guides with JavaScript disabled and with the account response delayed. Checked all 12 translations and confirmed the guides load without the game script, session requests or a WebSocket. The [server tests](tests/media/files.test.ts) verified the four sitemap entries, canonical URLs, game bookmarks and indexing exclusions. Physical devices, screen readers and a production search recrawl were untested.

## React updates on repeat encounters · December 16, 2026

Compared the same production client without (`2986311a`) and with (`0273636f`) the table changes on a crowded board. Used full Chrome for Testing 149 in the background on M3 Max with Metal, hardware rasterization and compositing, card art and eight WebGPU trails per match. After one uncounted match, ran eight pairs of fresh matches per viewport, balancing which client came first. Waited 225 ms after a confirmed install before starting the first HQ run and 1280 ms after each stop before starting the next run. Chat was open on desktop. No React instrumentation during timing.

Median CPU in milliseconds and total compositor slots across 16 repeat starts per build. Click measures event dispatch. Confirmed callbacks exclude nested style, layout, paint and GC. Confirmed CPU includes all work from the start of the response callback through layer creation.

| Metric | Desktop 1482×861 before → after | Emulated touch 390×844 before → after |
| --- | --- | --- |
| Click | 1.73 → 1.21 | 2.21 → 1.35 |
| Confirmed callbacks | 6.40 → 5.94 | 6.54 → 6.14 |
| Confirmed CPU | 15.47 → 15.16 | 17.45 → 16.62 |
| Updates over 16.7 ms CPU | 5 → 4 | 9 → 8 |
| Partial slots (flagged for smoothness) | 17 (13) → 18 (17) | 26 (26) → 26 (26) |
| Delivery intervals over 16.7 ms | 0/1963 → 0/1964 | 0/1992 → 2/2012 |

Mean click time fell in 8/8 desktop and 7/8 touch pairs. Confirmed CPU fell in 6/8 and 4/8. Stops also had shorter median clicks (3.51 → 2.48 ms desktop, 3.46 → 2.17 ms touch). Stop partials fell from 11 to 7 on desktop and 26 to 23 on touch. No stop delivery exceeded 16.7 ms. The consistent gain was in handling input. Repeat starts showed no reliable improvement in partial slots.

Of the 87 repeat-start partial slots, 85 first submitted between the confirmed React callback starting and the first full update being submitted. The remaining two submitted later. The offscreen compositor runs near 120 Hz. A partial slot can still deliver on time with an older main-thread update. Both 33.33 ms gaps on touch occurred on run three in adjacent candidate trials. The confirmed CPU times in those trials were 15.38 and 15.55 ms. Draws began 8.0 and 8.4 ms apart, then took 22.3 ms each from draw start to swap start. One first-use touch gap took 50 ms during settling, with 40.2 ms from draw to swap and two dropped slots. The original had two 25 ms desktop install gaps. These measurements include tracing overhead and don’t measure physical display timing.

Repeated the touch comparison in the opposite order for four more pairs. The click was faster in all four and the confirmed CPU was higher in all four. Neither build exceeded 16.7 ms between deliveries. Across all 24 repeat starts per touch build, median click CPU was 1.97 → 1.39 ms, confirmed callbacks 6.09 → 6.14 ms and confirmed CPU 16.04 → 16.67 ms. The number of confirmed updates above 16.7 ms CPU was 10 → 12. Partial slots were 36 → 38 and delivery gaps over 16.7 ms were 0/3002 → 2/3016. Across both viewports and batches, 107 of 109 partial slots first submitted during the confirmed update. Across 24 touch stops per build, median clicks fell from 2.91 to 2.14 ms, confirmed CPU from 17.67 to 16.24 ms and partials from 39 to 36.

Separate render counters and scheduling stacks on two desktop matches and one touch match per build showed the following.

- On pending repeat starts, desktop React component calls fell from 102 to 54–55 and touch from 101 to 54. All eight server tabs and 29 ice and root cards skipped rendering. Both went from 54 layout-effect setups to 23, including 47 → 18 handler updates. Publishing a handler doesn’t read layout. The same row skipped pending installs and stops. Cards with offers, warnings or unavailable actions still receive pending state.
- On confirmation, component calls fell from 211 to 205–206 on desktop and 184 to 179 on touch. Layout-effect setups fell from 98 to 96 and 90 to 88. On desktop, 47 of the remaining 96 published current handlers, including one per card. Another 15 checked whether a readout needed to reposition an open tooltip. The score buttons retained their display and opened the current ordered piles. Skipping resets of inactive keyboard sequences and an empty log preview removed extra calls to the table and log. The selection reset still repeats the table body within the same pass, before children commit and motion measures their slots.
- In a separate DOM comparison, all 42 card controls resolved the new decision. Exactly 35 tiles changed their accessible label, description and hover note on each confirmed start and stop. All 29 server cards gained or lost the destination hint. Two rig cards and four hand cards changed their actions. Seven rig tiles and all unchanged card counters skipped rendering. None of the 350 observed tile renders came from reference changes alone.

In Chromium and WebKit the gameplay walkthrough passed all 68 responsive configurations on the benchmark candidate, including short landscape phones, all Duo sizes, folds, safe areas and mixed input. Exercised hand and server inspection, install and repeated encounters, keyboard sequences across decisions, a pending install followed by an unrelated action, updated score and discard piles, rapid payouts and advances stopping before Score. All 114 eligible uninterrupted breaker trails met their endpoints. A second rapid tap to let ice fire after restarting via the keyboard was correctly rejected in both builds. Retried with separate deliberate presses. One slow Back check and one fixture startup timed out and passed on rerun.

The checkout also acquired independent AI and language updates during this comparison. Its final browser build `bc2a4648` has the same table code and CSS. Checked six reduced-motion configurations on that build and verified that both keyboard and pointer previews of recent log entries clear on the next decision. On two reduced-motion WebKit phones a chip covered the center of Inspect immediately after a canceled drag. Taps at the top of Inspect worked. With chat open at 1440×900, Chromium showed the decision panel overlapping the composer by up to 47 px for about 60 ms when pressing R. The original and candidate behaved alike. This overlap remains. No physical phone or visible display profiling. The release catalog validation, `npm run check`, all 384 UI tests and the production build passed. Verified the served shell and both bundle digests on port 4310.

## First encounter across matches and installs · December 16, 2026

Measured client `2986311a` on the same crowded desktop and touch boards in background hardware Chrome 149 below. In each viewport, used ten new browser contexts within one Chrome process. First use here means the first encounter on that page. The browser and driver caches may already be warm. Each page opened a second match via the lobby, without reloading. Checked that the first table unmounted, the page kept its time origin, both games reached the target server and all art loaded. Each match used five WebGPU effects. The page requested one asynchronous render pipeline across both matches.

In eight sessions, installed Daily Casts before the first HQ run, let Palisade end the run, waited 1280 ms, installed Fermenter and ran again. Waited either 225 or 1600 ms after each install confirmation. Each of the four combinations occurred twice, with both delays reversed for the next match. The other two sessions ran twice per match without installing. They have different cards in hand and rig. Compare the short and long waits at the same point in the match to hold the board constant.

Median main-thread CPU in ms from the confirmed React callback through layer creation. Four starts per cell.

| Encounter | Desktop 225 ms | Desktop 1600 ms | Touch 225 ms | Touch 1600 ms |
|---|---:|---:|---:|---:|
| First match, first install | 20.80 | 23.51 | 17.26 | 17.62 |
| First match, second install | 16.13 | 20.41 | 16.75 | 14.86 |
| Next match, first install | 16.69 | 14.85 | 15.20 | 17.64 |
| Next match, second install | 16.47 | 18.77 | 15.05 | 14.98 |

In the eight install sessions the first confirmed encounter per page took 21.70 ms on desktop and 17.60 ms on touch, versus 16.12 and 15.63 ms on the first encounter of the second match. The first match was slower in 8/8 desktop and 5/8 touch pairs. All four fresh-page no-install controls exceeded 16.7 ms too. The faster of the two waits varied across positions in a match. The smaller and less consistent touch effect and variability across sessions limit the precision of any estimated install penalty.

Comparing the 12 warmed starts per delay and viewport, median layout CPU from pointerdown until the confirmed callback began was 0.28 ms for the short wait and 0 ms for the settled wait on desktop. Touch was 0.98 versus 0 ms. Median click to the first full confirmed frame was 55.0 versus 54.5 ms on desktop and 50.2 versus 48.6 ms on touch, including the local server reply. The short delay produced a median pointerdown 252 ms after the install callback on desktop and 266 ms on touch. Separate desktop traces verified the install was moving at the short wait and settled at the long wait.

Across the 48 warmed post-install starts, 13/24 desktop and 6/24 touch updates exceeded 16.7 ms of renderer CPU. There were 23 desktop and 21 touch partial slots, of which 20 and 21 affected smoothness. All 5462 active offscreen delivery intervals fit in 16.7 ms. Across all 80 starts including first use and no-install controls, one desktop interval on the first run took 25 ms. There were no dropped slots. This test used an emulated phone on the same Mac.

The earlier 7.85 ms was the sum of callbacks during a confirmed update. This includes calls into native DOM and animation APIs. Synchronous style, layout, paint and GC are excluded. The click handler and server round trip precede the interval. In these install trials, median callback CPU on the first encounter fell from 10.60 to 6.25 ms between matches on desktop and from 7.81 to 6.21 ms on touch. Across warmed starts it was 6.48 and 5.61 ms. Desktop click dispatch itself took a median 1.78 ms on the warmed starts.

Two additional desktop sessions with V8 compilation tracing found 59 and 62 lazy function parses in the first confirmed encounter, taking about 0.65 and 1.19 ms of main-thread CPU including bytecode compilation. There were none in the following six confirmed encounters. This explains part of the first-use cost. The measurement doesn't establish the cause of every millisecond or the time that precompiling would save.

Separate high-resolution React probes examined two desktop sessions. For the first encounter of the second match, the probes attributed a mean 2.73 ms to component bodies and hooks, 1.10 ms to reconciliation and memo comparison, 0.87 ms to DOM mutations, 2.29 ms to effects and cleanup and 1.10 ms to other callbacks and scheduling. The instrumentation increased the mean total from 6.46 to 8.09 ms, so these numbers describe the distribution. All 42 board card wrappers and 35 tiles rendered once in that update. Their bodies accounted for about 0.47 ms combined. Board motion, server measurements, log following and audio each took about 0.3–0.55 ms excluding layout. The log’s scroll reset flushed earlier board changes.

One specific first-use cost occurred in the run ribbon. Its mean callback CPU was 1.13 ms on the first encounter versus 0.05 ms in the next match. Finding glossary terms and formatting links accounted for almost all of it. The glossary dictionary was already built. In four more fresh pages, a probe exercised only the word boundary and punctuation expressions with one- and two-byte strings on the first and last pages. The first keyword rendering took 0.060 and 0.045 ms elapsed after preparation, versus 1.020 and 1.090 ms on the other two pages. Preparation took 1.18 and 1.11 ms. Left the shipping client unchanged since the work already disappears on repeat and the probe moved it earlier. These component and V8 measurements can overlap.

In another four desktop sessions, alternated the crowded board with a four-server board with one ice per server, one remote root and three initially installed rig cards. Compared two repeated starts per match following an initial install and run. Going from the crowded board to the smaller one, median confirmed CPU fell from 15.52 to 14.29 ms, style and layout from 7.18 to 6.21 ms and exclusive callback CPU from 6.30 to 6.04 ms. Individual pairs varied. Most of the callback cost persisted on the smaller board.

## Card sizing and breaker trails · December 16, 2026

### Where the renderer spent 21 ms

Revisited the eight repeated desktop encounters on client `83fe74d6` below. From the start of the longest named callback after confirmation through Chrome’s next Layerize event, median renderer thread time was 21.68 ms. Splitting nested events into exclusive CPU time gives the following means.

| Work | Time |
|---|---:|
| Layout | 6.49 ms |
| Style recalculation | 4.29 ms |
| JavaScript callbacks, excluding browser rendering | 7.85 ms |
| Prepaint, paint and layers | 2.18 ms |
| Other | 0.56 ms |
| Total before rounding | 21.36 ms |

Geometry reads during the callback accounted for 6.10 ms of layout and 2.09 ms of style. In separate production builds with React timing marks, four confirmed repeats spent 2.70–3.09 ms rendering, 0.76–1.00 ms mutating the DOM and 7.94–8.94 ms in effects including forced layout. A component count found 42 board card wrappers and 35 card tiles rendered when actions changed across eight servers, the rig and hand. The confirmed decision removed eight run offers and changed the action notes on 29 installed Corp cards. Keeping Inspect buttons mounted or retaining empty server tabs gave no clear benefit.

A registered CSS length lets each row resolve its card sizing formula and pass the computed height to its descendants. It uses existing container sizes and introduces no position cache. In a separate test, replayed the DOM mutations from one repeat encounter forwards and backwards on the same live board with animations disabled. Alternated the complete stylesheets 24 times, taking the median of nine layout flushes per direction per batch after two warmups. Median forward time dropped from 6.35 to 4.25 ms on desktop and 7.25 to 4.30 ms on touch. Reverse time dropped from 7.05 to 4.60 ms and 8.15 to 4.95 ms, respectively. This measures only the browser’s work after the writes.

### Live gameplay

Compared `83fe74d6` and `2986311a` on the same crowded board, device emulations, warmup, alternating trial order and 225/1280 ms delays used below. Confirmed GPU compositing and rasterization in background Chrome 149 on the M3 Max. All eight WebGPU effects ran in each match. The table gives median renderer CPU in ms for the confirmed decision and the number of updates over 16.7 ms. First starts also include first use in each match.

| Phase | Desktop median | Desktop over budget | Touch median | Touch over budget |
|---|---:|---:|---:|---:|
| First start after install | 23.79 → 20.15 | 4/4 → 4/4 | 24.79 → 17.94 | 4/4 → 4/4 |
| Repeat start | 18.53 → 15.35 | 6/8 → 0/8 | 23.33 → 15.50 | 8/8 → 2/8 |
| Forced stop | 18.03 → 15.09 | 6/8 → 2/8 | 17.84 → 15.51 | 5/8 → 4/8 |

Mean style and layout CPU for the repeated desktop update fell from 10.13 to 7.03 ms. Every new desktop match had lower mean style and layout time for its two repeats than any old match. Deferring the breaker cue can also move some work past the first frame. Host load varied.

The first encounter still costs more. With the new desktop build, mean callback CPU excluding rendering rose from 6.35 ms on repeats to 9.72 ms after the install, and layout rose from 3.82 to 5.12 ms. The test combines a recent install with the first encounter in the match. On touch, all four first stops exceeded the CPU budget and all four second stops fit.

On touch, mean layout CPU for repeats dropped from 5.83 to 3.94 ms inside the callback and from 6.45 to 1.35 ms between the callback and layer creation. In one matched example, Chrome still marked 130, 31 and 12 objects dirty in the first three layouts. Those passes took 5.67, 3.18 and 3.06 ms before, and 3.21, 1.03 and 0.42 ms after. Over the whole repeat start, including the later breaker cue, median layout time went from 6.11 to 4.30 ms on desktop and 13.36 to 6.39 ms on touch.

Across the 20 starts and stops per build on desktop, active compositor intervals over 16.7 ms went from 1/2781 to 0/2780. Partial frames went from 15 to 13, with 6 → 9 flagged as affecting smoothness. Neither build dropped a frame. On touch, over-budget intervals went from 1/2814 to 1/2821. The maximum gap went from 33.33 to 25 ms, partials from 35 to 23, flagged partials from 34 to 23 and drops from one to zero. In the new build’s single 25 ms gap, draws started 8.33 ms apart but their swaps ended 19.87 ms apart. The renderer used 14.71 ms for that confirmed decision. The separate install window had one 25 ms gap per build on desktop and one → zero on touch. Counts describe offscreen delivery. Gaps were already rare, so these trials provide stronger evidence for reduced CPU work than for a change in frame delivery.

### Breaker cue and layout checks

The automatic scroll invalidated viewport coordinates and immediately canceled the old breaker trail. The cue now measures the two visible cards after the pan, arrival and endpoint glides finish. A 60 fps comparison sampled both builds at matched animation times on a 390 × 844 view. In separate real-time GPU playback, the old cue lasted about 17 ms and the new one about 400 ms. Input stays live.

Checked the built game in all 68 responsive configurations above, including both engines on the short landscape and ten Duo layouts. Ran two HQ encounters and forced stops, then rezzed ice on R&D and activated Cleaver with the expected payment. As Corp, selected ice on an empty board and installed it on a new remote. Across 400 comparisons of the two stylesheets including 60 live resizes, 9,456 card boxes and the other measured elements matched in size and integer offset. Computed margin differences were under 0.001 px. Three Corp checks passed on retry after targeting the exposed strip of the card at 320 px or waiting for fonts to reload on the folded layout.

All 114 uninterrupted HQ encounters with both anchors in view played the full cue (median 410 ms). Neither endpoint drifted at the sampled midpoint. The other 22 correctly skipped the cue with an anchor offscreen. Unrezzed R&D ice stayed hidden through approach. Mixed inputs included taps, mouse clicks, inspection and Escape. On desktop and portrait in both engines, wheel, key and resize events suppressed queued cues. A manual scroll or resize during playback canceled the active cue. Six reduced-motion checks including short landscape kept active markers and payment controls without playing effects. Mid-trail motion preference changes and a simultaneous peer reply on the same ice were outside the walkthrough. Tested in emulation. No physical phone or display timing was available.

## Card shadows during runs and inspection · December 16, 2026

Compared the built clients `7bf6f094` and `83fe74d6` on the crowded board described below. Used background Chrome for Testing 149 on an Apple M3 Max with ANGLE Metal, GPU rasterization and compositing verified. All art loaded. Each encounter match used eight WebGPU effects. Desktop was 1482 × 861 at 2× scale with chat open. Touch was 390 × 844 at 3× scale on the same machine. The headless compositor normally delivered at 120 Hz. These checks measure offscreen delivery. Host load varied.

### Changes and attribution

Starting a run changes the legal actions in the hand and rig, the active server, ice and the decision panel. The click can repaint the board before the server confirms the new decision. Stopping reverses many of those changes. Repainting a tile can also redraw overlapping cards that didn't change. In the detailed traces the compositor continued to request draws while Chrome's GPU process rasterized shadows and waited to schedule commands. Several deliveries then arrived together.

Tested removing shadows, using circular corners, giving the hand or server lights separate layers, and changing layout containment. The chosen change paints ordinary soft shadows behind the print on an inset rectangle. The print and sharp rim retain their original rounded corners. It adds one small, out-of-flow element per ordinary card, with no geometry reads or layer hints. Special lighting and shared stacks retain their original treatment. The glow can be slightly fuller at a corner. Timing and motion paths are unchanged.

Separate GPU traces on desktop show the change in work. Across the two repeat starts, the median number of Graphite rendering passes in the raster worker fell from 416 to 146 across the same seven tiles while pending, and from 413.5 to 178.5 across 39 tiles on confirmation. Both stops redrew 37 tiles on confirmation, with a median of 470.5 → 205.5 passes. Counts for stops use the order of the GPU commands to split overlapping batches. These instrumented runs are excluded from the frame timings.

### Run starts and forced stops

One practice match preceded eight measured matches per viewport. Alternated builds in ABBA BAAB order on desktop and BAAB ABBA on touch. Installed a card, pressed Run HQ 225 ms after confirmation and repeated the same encounter twice. Allowed 1280 ms after each forced stop for cleanup. Counted active gaps strictly over 16.7 ms and excluded idle or unknown compositor slots. An action counts once even if more than one delivery was late.

| Action | Before, actions with a gap | After | Before, late intervals | After |
|---|---:|---:|---:|---:|
| Desktop after install | 4/4 | 0/4 | 8/473 | 0/500 |
| Desktop repeat | 8/8 | 0/8 | 15/946 | 0/985 |
| Desktop stop | 8/8 | 1/8 | 19/1236 | 1/1279 |
| Touch after install | 3/4 | 0/4 | 3/502 | 0/521 |
| Touch repeat | 5/8 | 0/8 | 6/999 | 0/1013 |
| Touch stop | 8/8 | 0/8 | 8/1270 | 0/1296 |

On desktop all 12 starts previously had a gap while the command was pending. Nine also had one with the confirmed decision. All eight stops had one with the confirmed decision, followed by 11 more during the stop effect. For 41 of the 42 gaps, draws on either side started within 10 ms of one another. The new build had a single 25 ms gap with a confirmed stop.

Median time from draw to swap start for the full confirmed desktop frame fell from 12.42 to 1.42 ms for repeats and from 17.60 to 4.21 ms for stops. The corresponding median renderer CPU times from the decision callback through layer creation were 20.81 → 21.68 ms and 21.28 → 20.99 ms. Partial slots across starts and stops stayed at 25 per build, with 16 → 17 marked as affecting smoothness. Drops went from one to zero. A compositor animation can advance while the renderer is preparing the new decision.

On touch, median draw to swap start fell from 9.38 to 3.16 ms for repeats and from 12.84 to 2.14 ms for stops. Renderer CPU was 24.40 → 24.07 ms and 19.15 → 18.17 ms. There were 39 → 45 partials, with 38 → 42 flagged and no drops. The separate install window had one 25 ms gap per viewport on the new build. One old touch install stalled for 108 ms.

### Inspect and Back

First used three fresh Chrome processes and matches per layout on the old build. Inspected the same hand card eight times per match with a 400 ms pause on each side. Used Shift-click and Escape after hovering the fan on desktop, Inspect and Back taps on touch. No moves were made. Two 66.665 ms gaps occurred in the same first Inspect window on touch. The first began about 23 ms before the tap. Chrome reported a draw-to-swap delay of 113 ms. This does not establish that opening Inspect caused the entire stall or that the driver compiled a shader.

Neither layout repeated a 50 ms gap in the 84 warmed actions. There were shorter gaps over 16.7 ms in 38 of 42 desktop and 37 of 42 touch actions. The maxima were 33.33 ms and 25 ms respectively.

Then alternated the two builds with two matches per build and viewport, five Inspect and Back pairs per match. For warmed actions, desktop went from 15/16 with a late interval to 0/16. Touch went from 13/16 to 0/16. Across both layouts this was 28/1652 → 0/1695 intervals over 16.7 ms. All four desktop first opens and closes met the budget on the new build. Both first touch opens had one 25 ms gap each. Neither first touch close had a gap over budget. No slots dropped in these Inspect comparisons.

### Responsive checks

All 68 Chromium and WebKit cases above passed, including every Duo size, short landscape phones, safe areas, hinges and mixed input. Repeated 568 × 320, 390 × 844 and 1440 × 900 in both engines with reduced motion. Walked the hand with the pointer where applicable, inspected and dismissed a card, installed, ran HQ twice, stopped both runs, approached hidden ice on R&D, rezzed it from the Corp seat and stopped again. Verified the available breaker, marker placement, hidden artwork before rez, and the sidebar's return position. No covered controls or new sidebar overflow in 554 sampled frames. Checked the lighting for selection, aiming, links, guides, drag targets and grouped roots by temporarily applying their CSS states.

Compared the resting hand and encounter in the same desktop and portrait views with both stylesheets. Compositing the soft shadow slightly darkens the ordinary playable rim. The encounter light keeps its original appearance. A pan still cuts short the ice-to-breaker trail on some compact boards. Seven of the 35 layouts with visible anchors on the first run showed this behavior. Physical phone and display timing remain untested. The local build, release history, language checks and 384 UI tests passed.

## Crowded boards and card positions · December 16, 2026

### Cost of remembering the board

Compared the previous build (`0755c17a`), a cache prototype (`d5f63a7c`) and the simpler implementation (`1903674b`). Only the last one is retained. It skips duplicate hand measurements, unused title heights and redundant wrapper lookups. The prototype watched each server and the rig for changes, checked shared sizing and running animations, and translated saved rectangles with the ice bank or rig.

The [hardware benchmark](bench/play.mjs) used eight servers with 24 ice, five installed roots and eight installed Runner cards. In separate instrumented trials the prototype cut reads of server card surfaces from 30 to four on a repeat run. Most direct reads share a browser layout.

A paired comparison ran both readers on the same game DOM after flushing layout. Each used the previous decision as input. Blocks of eight calls alternated, with 64 calls per reader at each measurement. Values below are medians in milliseconds. The card reader includes flight origins and row offsets. The server reader builds layout slots independently of the art's pose.

| Reader | Original | Cache prototype |
| --- | ---: | ---: |
| Cards, desktop | 0.144 | 0.156 |
| Cards, touch layout | 0.134 | 0.159 |
| Server slots, desktop | 0.159 | 0.084 |
| Server slots, touch layout | 0.163 | 0.056 |

The layout-slot cache saved time on its own. Classifying DOM changes added roughly 0.06–0.09 ms per action before browser observer overhead. Including those checks and repeated slot measurements, the estimated cost of the two readers together was 0.31 → 0.32 ms on desktop and 0.39 → 0.31 ms on the touch layout. These short diagnostics used a busy computer and a 0.1 ms clock. Small differences give an order of magnitude only.

A separate correctness check compared 20,441 cached card positions and 137,236 local server slots against fresh measurements. Eighteen card positions differed by up to 1.43 CSS pixels around interrupted slides on three WebKit layouts. All server slots matched. Keeping the batched reads avoids the extra observers and the stale positions.

### Delivery in background Chrome

Headless Chrome for Testing 149 used Metal on an M3 Max. Verified hardware compositing, rasterization, all expected WebGPU cues and card art. Compared three builds in rotating order with 30 fresh games after four warmups. Tested desktop at 1482 × 861 and 2× scale and touch at 390 × 844 and 3× scale. Timed trials omitted the extra measurement hooks. The encounter preset started a run 225 ms after installing, let ice stop it twice and repeated the run each time. The other preset covered hand hover on desktop, inspection and return, taking a credit, drawing, installing and running.

The table gives active compositor delivery intervals strictly longer than 16.7 ms, excluding idle and missing slots. These are offscreen measurements on the same computer at roughly 120 Hz. Host CPU idle averaged 41%, 48% and 51% respectively. The timing differences are too small to attribute to either implementation.

| Layout | Original | Cache prototype | Retained build |
| --- | ---: | ---: | ---: |
| Desktop | 33 / 3,647 (0.90%) | 29 / 3,692 (0.79%) | 31 / 3,610 (0.86%) |
| Touch | 18 / 3,347 (0.54%) | 10 / 3,316 (0.30%) | 12 / 3,323 (0.36%) |

Both candidates averaged 12.05 document layouts per action. The retained build had 76 partial and four dropped compositor slots across 7,226 requested slots. A gap over 16.7 ms occurred in 22 of 30 desktop action windows and 11 of 28 touch windows. Of the 43 longer gaps, 34 started in the first 150 ms after a click. Repeat run starts accounted for 8 / 726 desktop and 3 / 749 touch intervals. Both layouts peaked at 25 ms on repeat starts.

The worst gap was 66.7 ms opening Inspect on desktop. It began 23 ms after the click. Chrome recorded 57.2 ms from draw start to swap start, after layout, with four dropped slots. No renderer main-thread task inside the gap took 1 ms. The trace doesn't isolate the cause of that wait. The longest touch interval was 25 ms. The build served locally also includes the concurrent Story changes (`7bf6f094`). Its JavaScript and CSS matched the built files.

### Walkthroughs

The simpler build passed the 68 responsive configurations in Chromium and WebKit, including all ten iPhone Duo windows, short landscape phones, hinges, safe areas and mixed input. Both seats followed 20 decisions per configuration. The test scrolled the mat and card rows, inspected a card, rotated ordinary viewports, installed ice and a new remote, installed cards in quick succession, took damage, trashed the trap, stole an agenda, drew and opened the eight-card discard picker. It used real controls for inspection, a draw and a Runner install, and sent the remaining moves through the local game server. The first own install started within 0.42 CSS pixels of the visible hand card center in every case. The 1114 × 720 vertical hinge timed out waiting for a revision and passed on an isolated retry.

Six reduced-motion checks retained the damage receipt without the install animations. No physical phone or foldable was available. Build, language and release history checks passed, with 3,140 passing regression tests. No changes to the appearance or timing of the effects.

## Learn to play, Story and glossary links · December 16, 2026

Across successive builds and individual retries, the walkthroughs passed all 68 emulated layouts with isolated accounts. These include all 29 sizes in Chromium and WebKit, every iPhone Duo layout, short landscape phones, the eight Chromium display and safe-area overrides and both mixed-input cases.

- In Learn to play, checked side selection, the course preview, the first race for agenda points, guided actions, Orders, lesson results, returning home and resuming. In Story, checked briefings, the journal, mission goals, route details, deck previews and choices and the chapter four result.
- Checked format help, valid and invalid decks, Workshop recovery, room restrictions, the waiting room and Skirmish. Checked that hovering or holding a keyword inside a control revealed its definition and that tapping still activated the control. Used native Chromium touch input and scripted pointer holds in WebKit with ordinary taps and clicks.
- Checked the Home puzzle, Field Guide, Free play, opening-hand coaching, the Palisade reading, advancement counters and the damage recap. Opened and dismissed definitions and checked rotation. Chromium at 669×867 and WebKit at 320×568 passed on individual retries.
- Checked localized screens in all 12 languages. On the final build, loaded each pack in desktop Chromium and verified translated prompts and definitions. Checked 278 messages per pack against the translator, including 180 previously untranslated AI hints. All 245 expected matches for nine key glossary entries resolved in each pack. Checked six coaching scenarios in English and all 12 translations, including public card and server names and a hidden agenda.
- The build, type, language and release checks and 82 focused tests passed. Verified the served script, styles and language packs on port 4310. The final AI wording and inflections received pack checks without replaying every AI action on every layout. No physical devices or native-speaker review.

## Rendering a new decision and ending a run · December 16, 2026

### Background hardware Chrome

Compared client `5d4f4b62` with `93708272` on the same local fixtures. Chrome for Testing 149.0.7827.55, Metal on M3 Max, hardware rasterization and compositing verified. Headless throughout. Mouse at 1482×861, scale 2, and emulated touch at 390×844, scale 3. Each screen had eight fresh matches in one browser, ordered ABBA BAAB. Card art loaded, six chat messages, chat open on desktop. Inspected Daily Casts and went back before timing. Started the first run on HQ 225 ms after an install, let Palisade stop the run, then repeated twice. Allowed 1280 ms after each stop for the strike, status and cleanup to finish. Verified six GPU trails before and eight including the two stops after. These isolated clients exclude unrelated work in progress on other screens.

Each cell shows before → after. The update is the median renderer callback containing the layout with the most dirty objects, including time spent recalculating styles and layout. Frame counts cover the whole interaction. Partials include late or incomplete updates. A full presentation can coexist with a partial report for the same interval. Flagged counts only those partials Chrome marked as affecting smoothness. A drop has no presentation.

| Screen and interaction | Per build | Update (ms) | Partials | Flagged | Drops |
| --- | ---: | --- | --- | --- | --- |
| Desktop repeat | 8 | 9.57 → 8.86 | 4 → 3 | 3 → 3 | 0 → 0 |
| Phone repeat | 8 | 10.60 → 9.70 | 14 → 13 | 13 → 13 | 1 → 0 |
| Desktop first after install | 4 | 14.71 → 13.59 | 6 → 4 | 6 → 4 | 0 → 0 |
| Phone first after install | 4 | 16.03 → 14.87 | 8 → 5 | 8 → 5 | 0 → 0 |
| Desktop run end | 8 | 11.22 → 9.94 | 2 → 0 | 0 → 0 | 0 → 0 |
| Phone run end | 8 | 11.99 → 11.49 | 12 → 15 | 11 → 13 | 0 → 1 |

- In a separate instrumented repeat decision with the narrowed component inputs, React invoked 408 → 148 component functions, including the same 55 mounts. Icons and their shapes accounted for 152 → 10, readouts 45 → 22, card counters 12 → 0, sleeves and their marks 22 → 0, chat bylines 6 → 0 and log entries 9 → 2. All 13 board cards reevaluated legal actions and 10 tiles changed display. The table makes two passes to clear old selections and advance feedback before committing. The new log entries, run marker, glossary, ice stats, status and break controls mount. These counts measure React calls, including work that leaves the DOM unchanged.
- In four separate desktop repeats per build, with phase markers only and 600 ms between runs, rendering and reconciliation took 2.99 → 2.41 ms, DOM mutation 0.73 → 0.69 ms and layout effects including browser work 5.63 → 5.73 ms. These builds predate the pan fix. On the uninstrumented build the updated repeat spent 1.91 ms in style and 2.06 ms in layout on desktop, 1.47 ms and 3.46 ms on the phone. Both median updates still exceed an 8.33 ms frame interval. A new legal decision changes actions, hand availability, the task and log together. Render savings alone don't remove that layout.
- Median layouts across a complete stop fell from 105 to 12.5 on desktop and 105.5 to 13 on the phone. The SVG-local layouts disappeared. Document layouts increased from 10.5 to 12.5 and 11 to 13 as the bounded canvas mounted and unmounted. Paint time fell from 14.21 to 3.48 ms and 16.48 to 3.87 ms. Renderer task time fell from 161 to 131 ms and 155 to 140 ms. The active canvas adds frame callbacks. The corresponding script time increased from 12 to 19 ms and 13 to 21 ms. Separate experiments showed the moving highlight in an auto scroller repainting the desk every frame even when the rows fit. Keep scrolling enabled when content grows.
- The earlier 92 ms gap occurred during an ice stop. The draw-to-swap stage took 90.38 ms with no renderer task longer than 1 ms during the wait. No evidence in the additional GPU traces identifies a shader compilation as its cause. The gap didn't recur in the matched run endings. The longest draw to swap during the updated stops was 15.77 ms on desktop and 11.29 ms on the phone. Offscreen presentation feedback still had gaps around 25 ms on both builds. All 16 repeat partials on the updated client began before the new trail. The updated phone had a drop before the confirmed update, and 12 of its 15 partials began before the strike. This is evidence of reduced renderer work, with no consistent improvement in frame delivery. Machine load varied. In a separate, heavily loaded desktop diagnostic, the old build spent 63 ms between draw and swap near the end of a stop, 54 ms on a repeat and 134 ms while installing. Similar waits at different stages argue against attributing the original gap to any one effect. Those runs are excluded from the timing table.

### Responsive and visual checks

- Used all 29 sizes in both Chromium and WebKit, plus the ten Chromium safe-area, fold and mixed-input overrides. Included every iPhone Duo layout and short landscape phones. These checks are emulations. The motion comparisons use synchronized 60 Hz samples or captured game keyframes over a still board. They show the choreography. Use the separate offscreen profiles for timing.
- At `70343b52`, checked the player controls, including portraits, pile inspection after a hidden card becomes public with no change in count, memory, keyboard and reduced motion. Desktop and mixed pointer checks included reversing over cards and tooltips, changes in credits, clicks and card counters. Two timeouts passed on individual retries. Confirmed new chat and existing rows, collapse, repeat badges, receipts, earlier card links, timestamps, focus restoration, nested inspection and search. Rechecked the full log at three sizes per browser with reduced motion and resizing. Older history anchoring was tested in the preceding pass. No separate replay or language-switch matrix.
- At `5e96b443`, tested both players on all 68 layouts for a stop by ice and a stop by an upgrade. For each, 78 views used hardware Chrome and 58 used WebKit SVG. The 11 offscreen ice sources showed only the breaking marker. Verified settled endpoints within 1 CSS px, captions, input passing through, removal on resize, and the ability to scroll a growing resolution and return to the original fit. The subroutine light and timing are unchanged.
- At `93708272`, fed the Corp’s before and after snapshots from local games to the running client and switched between cases on every layout. Checked a single public and private R&D loss, private group, one and three damage losses and a stationary private receipt. Verified artwork at peak size, fitted titles, visibility and orientation at the cut. The private reveal previously disappeared during a fast transition on four compact layouts. Chrome followed the shrinking scroll range as the hand moved. The automatic pan now uses the resting bottom measured by the board. Retested with the next snapshot arriving after 125 ms. The play and loss slides share their slight overshoot and settle, with no change to the release time. A recap moves as a single page. Reduced motion has no new movement.
- Reviewed the shared navigation and dialog entrances, hover reversals, card flights, resource and encounter feedback, sidebar, run stops and loss reveals. Kept the tint, intuitive pointer reversal and existing moving subroutine highlight. No blanket changes to durations or layer promotion. Did not replay every card-specific sequence or ambient scene.
- Build `0755c17a` also includes the separate Heist terminology changes. Reran the encounter benchmark with an install before the second run, full stops and both renderer modes on that build. The Runner interaction sequence, triple advance, triple payout, single damage and recap passed. The build, language and release checks and all 3,140 automated tests passed.

## Heist terminology and glossary · December 16, 2026

Used the shared responsive runner with isolated accounts. The 68 emulated cases include the 29 ordinary sizes in both Chromium and WebKit, all ten iPhone Duo layouts, short landscape phones, the Chromium hinge, fold and safe-area overrides, and both mixed-input modes.

- Across successive builds and retries, all 68 cases passed for the Safehouse, contacts, Corp files, the guide, Security, scout help, Vault, Dockworker, normal and urgent Audit, deck inspection, the raid tracker and briefing, guest Warehouse and the debrief. Checked rotation with Security open on ordinary layouts. Chromium touch cases included holding a keyword in the tracker.
- Repeated the debrief check on the final build in all 68 layouts. In desktop WebKit, a focus scroll had dismissed the R&D definition. Verified direct focus, Tab from the preceding term (Option+Tab in WebKit), click or tap and Escape. The definition stayed visible on focus and dismissing it left the report open.
- Finale intel, the guide and the deck editor passed across the matrix after rerunning timeouts. Checked the watched central and diverted ice, inner ice and open servers, localized ice types, glossary definitions, loan text, card inspection and returning to the editor. Checked text wrapping, scrolling, rotation and dismissal.
- Hovering or holding a deck keyword showed its definition without a card preview. Tapping it still opened Inspect. Hovering and holding the card title still showed its preview. Used Chromium touch input and scripted WebKit holds in the deck editor with normal WebKit taps. WebKit tracker holds were not tested. In both mixed-input cases, a stationary mouse over the popup could dismiss it on touch release. It remained readable throughout the hold, matching the existing subroutine help in Runner Breakers.
- Ran desktop Chromium walkthroughs in all 12 translated languages. Checked 125 Heist strings, 37 hint variants and 11 debrief outcomes against all 12 translation packs. Verified the Audit title and localized server names, plus active keyword definitions in English, Spanish and Simplified Chinese hints.
- The build, type, language and release checks passed, along with 57 focused tests covering Heist, hints, saved outcomes, solo play and replay links. Verified the served scripts, styles and language packs on port 4310. No physical devices or native-speaker review.

## Layout during encounter updates · December 16, 2026

### Background Chrome profiles

Compared `960dde2e` and `5d4f4b62` in headless Chrome for Testing 149 on an M3 Max. Verified hardware rasterization and compositing via Metal, both WebGPU cues on every run and loaded card art. Alternated builds across 20 fresh matches per screen size in one browser. Inspected Daily Casts, went back and ran on HQ three times, letting Palisade end the run twice. Installed Daily Casts 225 ms before the first or second encounter. Six chat messages, with chat expanded on desktop. Mouse at 1482×861 at 2× and emulated touch at 390×844 at 3×.

Each cell shows **before → after**. Work is the median per run window of about a second. Update time measures the callback containing the largest layout. Partial and dropped frames are totals across runs, deduplicated by vsync. A partial report can coexist with a full presentation for the same interval. Flagged frames are the subset of partials Chrome marked as affecting smoothness. A drop has no presentation.

| Run | Runs per build | Document layouts | Document layout (ms) | Update (ms) | Partials | Flagged | Drops |
| --- | ---: | --- | --- | --- | --- | --- | --- |
| Desktop repeat | 16 | 16 → 11 | 4.00 → 3.32 | 10.57 → 10.32 | 4 → 5 | 4 → 3 | 0 → 0 |
| Desktop first after install | 6 | 20.5 → 15 | 6.08 → 5.65 | 14.44 → 13.18 | 7 → 6 | 7 → 6 | 0 → 0 |
| Desktop repeat after install | 4 | 21.5 → 15 | 6.25 → 4.82 | 11.14 → 10.60 | 3 → 2 | 3 → 2 | 0 → 0 |
| Desktop first without install | 4 | 15 → 9 | 4.39 → 3.72 | 17.19 → 15.42 | 3 → 4 | 0 → 0 | 0 → 0 |
| Phone repeat | 16 | 13 → 11 | 6.62 → 6.25 | 8.94 → 8.95 | 5 → 8 | 5 → 8 | 0 → 0 |
| Phone first after install | 6 | 21.5 → 19 | 11.16 → 11.87 | 13.58 → 14.09 | 7 → 8 | 7 → 8 | 0 → 0 |
| Phone repeat after install | 4 | 19 → 16.5 | 9.68 → 10.16 | 9.59 → 9.86 | 4 → 1 | 4 → 1 | 0 → 0 |
| Phone first without install | 4 | 16 → 13 | 10.20 → 9.73 | 15.48 → 14.97 | 11 → 9 | 11 → 9 | 0 → 0 |

- Separate traces with invalidations and stacks showed the rail measuring the first large layout, which included changed legal actions, labels, the decision panel, totals and log. New decorations followed by geometry reads forced more layouts. Fades, glides, removal of the previous outcome, mounting and removing two WebGPU canvases and click feedback also registered document-rooted work. Neither WebGPU trail needed layout on each tick.
- In the desktop encounter callback, the median went from three document layouts to one. On repeats the largest pass touched 157 → 152 objects out of about 920 and took 2.27 → 2.29 ms. Other document passes combined took 1.66 → 0.94 ms. Stable lights and buttons led to more separate paint events on repeats (44 → 72), with paint time down from 3.79 to 3.24 ms. After an install the first run painted the document 35 → 18 times and spent 6.13 → 4.61 ms painting. Renderer CPU time was 96 → 98 ms on repeats, 125 → 119 ms on first encounters after installing and 131 → 121 ms on warmed encounters after installing.
- Of 17 updated desktop partials, 16 started before the first new trail animation and one within 0.3 ms of it. Six of the eight after an install had a report of missing raster content. Even the warmed encounter update still exceeds the 8.33 ms interval. On the phone the callback went from two document layouts to one. All 26 partials began before the cue. Every repeat partial on both phone builds had a full presentation report for the same interval. Phone layout time after installing went up despite fewer passes. Across the 120 measured run starts there were no drops or presentation gaps above 16.8 ms. Separately, one phone run ending on the updated build had a 92 ms gap and ten drops. The trace shows 90 ms from compositor draw to swap and no corresponding long renderer callback. Its cause remains unconfirmed. These counts do not establish a consistent frame-rate gain.
- Rejected a delayed start for the install dash. In preliminary testing the phone went from 11 to 21 partials over ten first encounters despite fewer paint events. Four more trials each with the delayed dash produced eight partials with the original counter and eight with the settled counter. Restoring the original dash timing reduced these counts to three and four. Holding its offset briefly had no advantage in a separate comparison. The final build keeps the original dash and settles the hidden initial number. A separate 1300 ms install control still produced partials. One previous-build control had a 450 ms compositor stall starting during installation, delaying the click. The preliminary tests are excluded from the table.

### Responsive checks

- Exercised the 29 sizes in both Chromium and WebKit, the ten Chromium overrides, all iPhone Duo layouts and short landscape phones. Used touch and pointer as appropriate. Build `2f3540f9` includes the final run, install and log changes. The subsequent `5d4f4b62` also retargets both feeds on an immediate reversal of the decision panel.
- The HQ signal landed within 0.5 CSS px of its intended stop across all 136 seat views (hardware Chrome and WebKit SVG). Both glows, ending the run, hand fit and reduced motion passed. S-Dobrado bypasses and Baker redirects passed on desktop and phone in both engines. Separate desktop and phone samples preserved the click ripple and settled colors.
- All 272 installs passed on the 68 layouts, including a program from hand, a resource with counters, a hosted program and hardware. Checked keyboard, rotation, Escape, reduced motion, visible art, badge cleanup and arrival at the destination. An early interruption now shows the small number at its resting size and color while the larger change tally continues to rise.
- Checked inspect and Back, the log, chat and encounter on all 68 layouts. Both browsers preserved history through two encounters within 0.75 CSS px of the anchored row. Returning to Latest resumed highlights and repeated-action badges. Rechecked all 32 sidebar cases on the subsequent build. Across 21 immediate reversals the composer, log, slot and controls stayed in place. In Chromium at 768×1024 and 1114×720 with a vertical hinge, an entering glossary link briefly passes behind the fixed toolbar during the forward slide. All controls are available at rest.
- The final build passed the rapid-action suite at all 68 layouts, covering credit payouts, undo, advancement, tags and paid abilities. The gameplay benchmark also passed with `PERF_INSTALL_RUN=2`, advance, payout and the Runner interaction sequence. Browser emulation only. Offscreen frame feedback does not measure a physical phone or display.

## Curved run trails and encounter lights · December 16, 2026

### Background Chrome profiles

Compared `7ed3e9dd` with `757a9846` using SVG and WebGPU. Chrome for Testing 149 on an M3 Max via ANGLE Metal with hardware compositing and rasterization enabled, offscreen at about 120 Hz. Interleaved 33 fresh games, one browser per batch, three runs per game. Checked for missing card images. Each WebGPU game configured six trail canvases. On desktop, opened chat before running. See the [motion notes](ui/table/MOTION.md) for benchmark switches.

Each cell compares **previous build / new SVG / new WebGPU**. CPU time is median renderer main-thread time over the roughly one-second action window. Layout and paint counts are medians. Frame counts are totals. Flagged partials are the subset Chrome says affected smoothness. Each vsync with a desired update counts once, even when it reports both a presented main frame and a late secondary update.

| Run | Trials per mode | CPU (ms) | Layouts | Paints | Partials | Flagged | Drops |
| --- | ---: | --- | --- | --- | --- | --- | --- |
| Desktop repeat | 18 | 137 / 149 / 106 | 102 / 102 / 18 | 256 / 260 / 43 | 8 / 1 / 5 | 6 / 0 / 4 | 0 / 0 / 1 |
| 225 ms after install | 6 | 179 / 187 / 137 | 102 / 102 / 20 | 284 / 286.5 / 89.5 | 6 / 12 / 7 | 4 / 7 / 7 | 0 / 0 / 0 |
| 1 s after install | 3 | 138 / 178 / 101 | 100 / 100 / 18 | 254 / 257 / 44 | 8 / 4 / 4 | 5 / 4 / 3 | 0 / 0 / 0 |
| Phone repeat | 4 | 105 / 115 / 97 | 101.5 / 102 / 17 | 274.5 / 277 / 66.5 | 2 / 1 / 1 | 2 / 1 / 1 | 0 / 0 / 0 |
| Phone 225 ms after install | 2 | 133 / 167 / 127 | 103 / 103 / 21.5 | 346 / 347 / 140.5 | 4 / 2 / 2 | 2 / 2 / 2 | 0 / 0 / 0 |

- Repeated desktop runs had a median 84 layouts confined to the run and breaker SVGs. WebGPU removed these. Both renderers still had 16 document-rooted passes and usually two for the previous outcome signal. A document root doesn't mean every element needed layout. On an empty page with the same animated SVGs, the moving tips and scaling rings alone caused 91 layouts in 91 frames. Animating just the dashes caused two, opacity alone zero. With the glows held constant, median total layout time in the live match went from 7.1 to 4.1 ms. The larger savings came from preparing compositing layers (41.1 to 7.3 ms) and hit testing (13.4 to 1.9 ms). Script time increased from 11.7 to 21.4 ms. These are overlapping trace categories.
- Kept WebGPU for the moving run signal and encounter tether because it saved work. Partial frames showed no consistent improvement. All seven partials with WebGPU 225 ms after installing began before the first trail animation. The longest update in these six games took a median 14.1 ms. The one repeat drop was 437 ms into a trail. The longest non-idle presentation gap in the desktop repeat windows was 16.7 / 16.7 / 25 ms. No phone run had a gap over 16.7 ms. An earlier, separate two-shader pilot showed a 192 ms first-use gap despite completed async compilation. The cause was not isolated.
- Kept the existing blade and sparks. Compared 12 desktop and 10 phone-size damage reveals, including first use and repeats. Neither renderer had a partial or dropped frame during the 623 ms sweep. With WebGPU median instrumented main-thread time during the sweep increased from 15.5 to 21.0 ms on desktop and 15.0 to 23.2 ms on the phone. Whole-reveal measurements also include other changes in the experimental build.
- Desktop used 1482 × 861 at 2×. Phone timings used 390 × 844 touch emulation at 3× on the same Mac. Browser and driver caches could be reused, host load varied, and this did not measure power, GPU utilization, physical screens or mobile GPUs. The visual comparisons sample the animations separately at 60 fps.

### Responsive walkthroughs

On build `757a9846` all 68 configurations above passed the encounter and install walkthroughs. Both Chromium and WebKit covered every ordinary size, including short landscape and all ten Duo layouts. Chromium also covered both mixed input modes, display features and safe areas.

- Checked normal and reduced motion, interruption, target, hit areas, status and totals, breaking or letting ice resolve, and opacity-only feedback. Two desktop samples taken at 160 ms during heavy load were short of full opacity. Both reached the expected value on recheck after transition end. Rotated the live board. Flipped real hidden ice at 320 and 1440 px and checked both seats on redirects and replacement breaches at 390 × 844, 568 × 320 and 1440 × 900. Only simulated warning and guide CSS states. An existing click-spend receipt briefly overlapped the R&D breach label in short landscape.
- Checked 272 Runner installs including program, resource and hardware, early finish, cancel, edge exit and reduced motion. Forced a hardware slot offscreen to exercise the exit. Rotated 60 cases and sent resize events to the eight with overrides. No stuck flights, covered prints or horizontal page overflow.
- Additionally checked hardware Chrome in all 39 Chromium configurations. Held compilation pending through one attack, enabled the pipeline for a repeat, stepped both effects and interrupted them with reduced motion. Both paths showed the uplink in all 39. Both showed the shorter tether in 21 where its anchors were visible. Verified reuse of a single pipeline through the lobby into a second game in the same document, SVG after device loss and refused compilation, and both seats including an event-initiated run on desktop and phone. Hardware rendering on mobile browsers remains unmeasured.
- A separate 390 × 844 Corp check found that the first attack could aim below the marker in both paths. The Runner targets matched across the matrix. The build, language and packaging checks, release-note history and all 3,140 tests passed.

### Corp trail landing on stacked boards

On a 390 × 844 Corp board the encounter took away the space for the opponent's Grip. The resize observer removed the 46 px fan just after both renderers had sampled the server position. In `960dde2e` the stacked Corp hand fit updates on entering or leaving a run. The row glides to the new slot and the signal targets the final marker. No repeated geometry reads are needed along the curve. The player's own hand sizing rules are unchanged.

The profile table above uses the preceding build. Rechecked this build with the Runner benchmark during other validation. Excluded those timings from the comparison. Both WebGPU repeats had 19 layout events. SVG had 107 and 103. Neither path reported a partial on those repeats. The immediate post-install encounter still had two with WebGPU and one with SVG.

Checked 136 live arrivals, both seats across all 68 configurations. At 450 ms after launch, compared the trail endpoint with the actual marker. All 78 hardware Chrome and 58 WebKit SVG signals landed within 0.5 CSS px on each axis. The player's own hand height stayed stable throughout. In the original 390 × 844 case the fan correctly stayed hidden until the result cleared and enough space returned. Repeated the build, packaging and language checks, release-note check and all 3,140 tests successfully.

## Encounter updates and first-use GPU work · December 16, 2026

### Frame delivery

Compared `e2d0a7a9` with `7ed3e9dd`. Used headless Chrome for Testing 149 with hardware rasterization and compositing on an M3 Max via ANGLE Metal, 1482 × 861 at 2×, about 120 Hz. Balanced six pairs of fresh games in one browser. Verified card art. Moved the pointer, opened chat with six messages, inspected a card and went Back. Made three runs into rezzed ice, letting the subroutines end the first two. Reproduce the sequence with `PERF_ACTION=encounter PERF_WARM_INPUT=1` in the [gameplay benchmark](bench/play.mjs). Stacks, React profiling and shader diagnostics were separate from timing.

Counts deduplicate reports per frame. A partial can include a successful presentation and a late secondary update. Flagged counts the subset Chrome says affected smoothness. The callback column is the median longest main-thread JS callback, including time in synchronous style and layout. It excludes the wait for the server.

| Action | Trials per build | Callback (ms) | Partial | Flagged | Dropped | Median paint events |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| First HQ run | 6 | 22.04 → 16.78 | 20 → 6 | 17 → 0 | 0 → 0 | 368 → 256 |
| Next two HQ runs | 12 | 10.89 → 9.55 | 1 → 4 | 1 → 2 | 0 → 0 | 391 → 256.5 |
| End the run | 12 | 13.28 → 12.99 | 25 → 4 | 19 → 0 | 0 → 0 | 387 → 258.5 |

- The server was still interpolating shadow, border and label colors when the confirmed decision arrived. Fading the frame and switching the label alone cut flagged partials from five to zero over two first runs per build, with the same 19.8 ms median callback. Leaving the server title caused the same overlap on run end. The ice and breaker outlines and resource colors also changed during the decision. Keep them synchronized with the actions. The curved run and outcome signals still use SVG stroke animation.
- The first two-byte decision heading caused a second compilation of a large glossary expression. Index phrases by their first character, longest first, and keep the Unicode boundary rules small. Skip the symbol scan on plain text and look up exact card titles directly. In three separate profiling pairs the median first React render took 10.2 → 5.9 ms. Repeats took 4.5 → 4.6 ms. Compared glossary text and links on 147,370 English and translated catalog strings with no differences. An out-of-catalog spelling using a long s (`ſuccessful run`) can now link the word “run” alone.
- The repeat results show little evidence of improved delivery. Both remaining flags fell within the update. In the first-run window, median layout count stayed at 98 and total layout took 7.25 → 7.53 ms. Time from the start of the callback to the following paint fell from 25.56 to 20.37 ms. In the separate standard Runner sequence, Draw and the first encounter after an install each still produced two flags. Three rapid advances produced one. No drops in those actions. Finishing existing fades early did not consistently eliminate partial frames. Their timing is unchanged.

### GPU pipeline diagnostics

On first firing the ice, Chrome compiled two Metal pipelines for the sweep clipped inside a rounded subroutine row. Elapsed initialization took 227 and 160 ms, with 233 and 175 ms presentation gaps. Relaunching the browser with the driver cache intact took about 1.3 ms per pipeline. Hidden, offscreen, transparent and visible isolated copies of the sweep failed to warm the two variants used in the live decision.

Changing the inner clip to a rectangle eliminated both variants. In the new build the first run created 14 pipelines and firing the ice created one, with a maximum initialization time of 1.22 ms. Two repeats and a new match with different artwork loaded in the same tab and origin created none during either action. A separate light capture recorded one drop at the second run end. Reuse depends on browser and driver caches. No custom shaders or match-start warm-up were added.

Separately compiled and drew a custom sweep on hardware WebGPU using [asynchronous pipeline creation](https://www.w3.org/TR/webgpu/#dom-gpudevice-createrenderpipelineasync). Under the same worker restriction as the game, the page call returned in 0.2 ms and completed in 84.3 ms with 10 animation callbacks in between. One pipeline rendered three different target sizes with pixel checks. Chrome also exposed [parallel compile status](https://registry.khronos.org/webgl/extensions/KHR_parallel_shader_compile/) on both WebGL contexts. These APIs apply to programs owned by the page. [Chromium’s own pipeline preparation](https://chromium.googlesource.com/chromium/src/%2B/master/gpu/command_buffer/service/shared_context_state.cc) runs inside the browser. The standalone experiment neither warms that cache nor measures gameplay frame delivery.

### Walkthroughs

- All 68 [responsive layouts](CHECKS.md#responsive-ui-checks) passed on the new build in Chromium and WebKit. Checked title and tab hover with a mouse, focus, tapping or pressing the server, entering the encounter, the credit and hand counts, card outlines, firing the ice, two glossary links with descriptions and breaking with the installed tool. Repeated in reduced motion. No tether or break signals in reduced motion. With motion enabled, offscreen endpoints can suppress one or both signals. Verified that the visible signals mount under the shared effects parent.
- In both engines, rotated a live 390 × 844 encounter to 844 × 390 and 568 × 320. Opened and dismissed the resolution glossary, started a fresh run, rotated back and broke with Cleaver. No stale signal. All 68 [repeated action walkthroughs](tests/audit/rapidActions.mjs) passed for both seats, including payout and undo, advancing up to a scoring opportunity, removing tags and repeating a paid ability in an encounter. The build, source and language checks and release history passed. All 3,140 game tests passed.
- Compared Inspect, Back, run start and opening chat in the original sliding sidebar (`f52b04da`) and the 180 ms slide (`f42d8cc9`). Sampled the real animations at 60 frames per second. In this desktop layout the original height animation first moved the top edge 58 px on Inspect and 24 px on run start in the opposite direction as the toolbar changed size. The current transform starts at the previous edge. Gameplay measurements are offscreen and separate from animation samples. No physical phone or screen reader was tested.

## Sidebar motion, damage readout and repeated actions · December 16, 2026

### Game walkthroughs

- Opened a card decision, went Back, interrupted the slide with Escape, opened the log and attacked HQ in Chromium and WebKit across [all 68 emulated layouts](CHECKS.md#responsive-ui-checks) on `150e21a4`. With a populated sidebar at 1440 × 900 and 1280 × 600, panel and chat began together and kept a 7–9 px gap while following new messages and reading history. The log header held still. The sidebar slides for 180 ms. Short landscape, stacked phones and other layouts sharing a scrollport use at most 4 px of travel.
- The first version let the moving panel temporarily extend the scroll range on tablets. Rechecked 768 × 1024, 1024 × 768, 820 × 1180, 1180 × 820, a hinged 1114 × 720, and desktop layouts on `cf04564f`. Checked touch and mouse controls in both directions, rotation, reduced motion and a simulated hold mid-slide. Opening chat at 1280 × 600 could still move the sidebar with the wheel. Verified layout containment on the chat rail in both engines. On `e2d0a7a9`, checked toolbar, header and scroll range at 0, 33, 90 and 240 ms in all four desktop transitions.
- Checked single and grouped net damage, both seats, duplicate names, private grip cards, lethal damage, reduced motion and menu, rotation and Escape interruptions across the full matrix on `cf04564f`. Retried a mixed-input tap after the prevention prompt settled. The artwork and readout fit in all cases. On `e2d0a7a9`, exercised full prevention, core and meat damage on 382 × 580, 568 × 320 and 1440 × 900 in both browsers. Rechecked net and lethal damage there and on 768 × 1024 and 1180 × 820.
- Opened a program picker, checked full-size or compact art against the available space, inspected a card and installed a program across all 68 layouts on `150e21a4`. Rechecked fit after rotation on ordinary touch viewports. On `cf04564f`, exercised both seats, repeated actions and undo, payout and advancement tallies, stopping before a score, discards and drag targets on all 68 layouts. Compared the previous and new styles for server size and drag dimming. Rotated ordinary layouts during discard. Retried 667 × 375 and 844 × 390 with the touch centered clear of Inspect.
- No physical phone or screen reader was tested. The production build, source and language checks and release history passed. The first full test run had a one-minute discrepancy between spectator room activity timestamps. All 3,140 game tests passed on a full rerun.

### Frame delivery

Headless Chrome for Testing 149 on an M3 Max reported hardware compositing and rasterization via ANGLE Metal, with frames scheduled about 8.33 ms apart. Desktop was 1482 × 861 at 2×, phone 390 × 844 at 3×. These are offscreen results. A partial can include a full presentation with a missed secondary update. The flagged subset is the number of partial updates Chrome considered to affect smoothness. Gaps measure the time between distinct presentations when updates were requested.

Initial comparisons and the earlier Canvas study used a symlinked art library. The server refused some card images. Repeated the comparisons below with actual card art, verified loaded images and added a guard against image response errors in the [benchmark](bench/play.mjs). The new benchmark also marks readout expiry in the renderer. Compared `006560f3` with `e2d0a7a9` unless indicated otherwise.

#### Damage

In a same-build control, Chrome promoted a 378 × 838 seat ribbon behind the invisible damage flash. Removing the receipt forced three table tiles to rasterize together and a wait for the GPU to schedule work. Putting the flash above the seat contents and letting it finish at its resting opacity prevented promotion and eliminated all three raster tasks. The same resting opacity applies to the flash on the game result. The title list keeps its layer until the receipt disappears.

Four paired phone games per build, three losses per game. Each hit lasted about 4.1 s. The previous 41.66 ms gap did not repeat. On seven old hits, presentations bunched up with a 25 ms gap starting 2.5–10.6 ms after expiry. There were no such expiry gaps in the new build. Neither version recorded partial or dropped updates in the expiry window.

| Phone sample | Expiries with a gap of 25 ms or more, previous → updated | Partials during the hit (flagged), previous → updated |
| --- | ---: | ---: |
| First hit in each game | 2 of 4 → 0 of 4 | 8 (4) → 8 (4) |
| Subsequent hits | 5 of 8 → 0 of 8 | 8 (4) → 6 (3) |

Worst expiry interval was 25.00 → 16.67 ms. Both versions also had two 25 ms intervals earlier during the reveal. No hits dropped a frame. One paired desktop game had three 25 ms expiry gaps before and none after, with one unflagged partial during the hits on each build. One earlier gap on the updated desktop build reached 33.33 ms during the lift with no concurrent layout. Across both viewports every partial was in the first 65 ms of setup. The improvement at expiry did not eliminate all delay elsewhere.

#### Rapid repeats

Compared four warmed triples per action and build with card art and fonts loaded, six servers, twelve pieces of ice and five installed Runner cards. Reversed the order of the builds across groups and initialized audio and pointer input before recording. One control dealt one fewer card to avoid opening the discard picker after the third advance. No change to the actual game rules. All builds already accepted the same three undoable actions.

| Triple press | Median first press to third confirmed board update, ms | Median elements restyled | Median layout time, ms | Total partials (flagged) |
| --- | ---: | ---: | ---: | ---: |
| Advance, discard required | 89.29 → 68.83 | 4,428 → 3,045 | 12.07 → 8.61 | 10 (3) → 4 (2) |
| Advance, no discard | 75.83 → 66.09 | 4,434.5 → 3,070 | 11.53 → 7.44 | 10 (5) → 2 (0) |
| Regolith payout | 75.63 → 67.19 | 4,547.5 → 3,385.5 | 11.78 → 8.69 | 5 (1) → 2 (2) |

The original rise from 19 to 29 partials did not recur under these conditions. An additional control on `316d907e` recorded 11 (5 flagged) with a discard and 10 (3 flagged) without. All partials in the verified trials were in the first 250 ms. None of the 32 batches dropped a frame. Element counts sum style work across passes, including repeated checks of the same element.

A trace of the original burst showed mouse and audio initialization competing with the early decisions. Broad ancestor selectors made each new tally and retiring log highlight invalidate styles across the table or feeds. Each of three log flashes affected roughly 150 elements. Use explicit server-row state, localize feed visibility, remove the final stamp with its outline and skip repeated full-art trials at unchanged picker sizes. Processing several confirmations in quick succession can still miss a secondary update. The third confirmation opening a discard prompt added work, but neither that prompt nor the new outline consistently explained the earlier partial count.

#### Sidebar

Four games per build, alternating order and using the same board and six chat messages. Expanded chat, warmed the pointer and inspected once before timing three more inspect/Back cycles per game. Ran into rezzed ice once per game.

| Action | Median layouts | Median style time, ms | Median layout time, ms | Total partials (flagged) | Total drops |
| --- | ---: | ---: | ---: | ---: | ---: |
| Inspect and Back | 9 → 7 | 8.30 → 7.15 | 3.38 → 2.98 | 0 → 0 | 0 → 0 |
| Run HQ | 98 → 98 | 37.84 → 29.23 | 7.42 → 6.30 | 10 (8) → 13 (10) | 2 → 0 |

Every flagged run update on the new build began 37–58 ms into the sample, around the 17–20 ms callback that applies the encounter. Chrome also reported SVG strokes and path distances animating on the main thread. About 80 small layouts after 140 ms took 2.6–3.3 ms combined. The live sidebar uses translation and static clipping. It does not interpolate height or resize the feeds each frame. The drop and partial counts show mixed results for run start.
## Single-card reveals and counter pulses · December 16, 2026

- Compared a played Sure Gamble with single-card damage and public and private R&D trashes in live games across [all 68 emulated layouts](CHECKS.md#responsive-ui-checks), including short landscape, Duo hinges, safe areas and mixed input. Distributed Quick, Steady and Relaxed across the cases. Checked the flip, release, title, cut artwork, prompts and interruptions in Chromium and WebKit. The face now holds for 544, 952 or 1,414 ms, respectively. Private cards still turn facedown before the cut. At Quick with an artificial 600 ms image delay, the title could appear before the art. Neither the animation nor the decision waits for a download.
- Verified the access signal’s source, bends and destination with the remote in view on all 68 layouts. The initial timing and access checks used `7f895543`. Reran cases interrupted by a host sleep. On `006560f3`, checked three damage presentations per layout, including a single hit, a group and reduced motion. All 204 showed artwork. Checked private badges and card backs on 29 short, narrow and desktop layouts. The slash crossed the pupil and cleared the label. No physical phones or screen readers were tested.
- Took three rapid payouts, undid them and tried to advance three times with only two advances left to score. All 68 cases preserved the tally, used one payment outline, joined the advance trails and stopped before scoring. The build, translation checks, release history and 3,140 game tests passed. The [Chrome benchmark](ui/table/MOTION.md#profile-changes) now records repeat hits or recaps and can capture separate GPU diagnostics.

### Investigating the stalls

The old build (`316d907e`) could pause early during GPU rasterization or late when the names returned to the damage readout. Chrome recorded two early waits of 86 and 74 ms. A control that hid just the card and cut still waited 138 ms for the GPU to schedule overlays after restoring the text. A separate opacity layer for the list removed the header and list repaints at that transition. Keep this layer only for the short-lived readout.

On a fresh Chrome process, the original created 11 GPU pipelines during the first hit, then zero for two more hits and zero after loading a different match in the same tab. Simplifying the title, route and eye reduced the first count to eight. The new build used one additional blend variant on hit three and none on the first hit of the next match. No observed pipeline had to compile twice. These traces support reuse on this machine across a page reload between matches. They cannot rule out cache eviction or new variants.

During partial prevention, two independent effects accompanied the same damage reveal. The SVG access ring and trail triggered layout or paint each frame. Switching to fixed strips and a scaled ring reduced median layouts per hit from 74.5 to 21 in six paired trials. Chrome still flagged two late updates at the flip in most samples. Its main-thread animation reports lasted as long as the animated dashes around the card spending a power counter. Animating only the outline's opacity removed those flags and the repeated SVG paints in three consecutive hits. The final build shares the fixed outline with other counter changes and the access trail geometry with advancement.

### Repeat hits and the Canvas comparison

**Measurement limitation.** A later check found that the profiling server rejected printed card images from a symlinked art library. This includes the timed DOM/Canvas trial below. The separately checked visual examples used the actual artwork. Treat the old timing results as a comparison with incomplete artwork. The Chrome benchmark now rejects failed image responses.

Chrome for Testing 149.0.7827.55 ran headless at approximately 120 Hz on an M3 Max. Verified Metal GPU compositing and rasterization. Compared the previous local build, the optimized browser animations and a temporary Canvas 2D version. Four groups per viewport, with the order balanced across groups. Each game had three hits with a different lost card each time. The table excludes the first hit of each game. It covers the damage decision through expiry of the text receipt and includes the return of the names. The extra 120 ms after expiry is reported separately.

| View | Variant | Layouts | Paints | Main thread, ms | Partial (flagged) | Drops | Largest gap, ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Desktop | Previous | 73 | 205 | 123.84 | 12 (12) | 0 | 25.00 |
| Desktop | Updated | 19 | 73 | 101.55 | 1 (0) | 0 | 25.00 |
| Desktop | Canvas trial | 20 | 63.5 | 113.10 | 1 (0) | 0 | 25.00 |
| Phone | Previous | 70 | 198 | 107.03 | 14 (14) | 0 | 41.66 |
| Phone | Updated | 15 | 63 | 86.71 | 15 (8) | 0 | 25.00 |
| Phone | Canvas trial | 16 | 53 | 91.26 | 0 (0) | 0 | 16.67 |

Counts of layouts and paints and observed main-thread time are medians per hit. Partials and drops are totals over eight repeat hits per row. A partial includes a full presentation with a missed secondary update. Flagged partials are the subset Chrome classified as affecting smoothness. Gaps measure distinct offscreen presentation times with updates requested. A burst of bunched presentations can produce a gap even when Chrome records zero drops. Desktop was 1482 × 861 at 2×. Phone was 390 × 844 at 3× on the same computer.

The Canvas trial drew only the blade, glows, sparks and trails, using the card animation clock and a cached sprite sheet. Both versions used the same timing, artwork, captions, cut halves and decisions. Compared the visible cut on desktop and phones, including the private back. Checked Escape, fast completion on input and reduced motion. The trial removed 15 nodes from the cut and added about 109 animation-frame callbacks per cut. Median main-thread time during the cut increased from 20.61 to 31.47 ms on desktop and from 19.37 to 26.28 ms on the phone layout. The worst desktop cut interval rose from 16.67 to 25 ms. The phone cut interval stayed at 16.67 ms. Canvas helped phone presentation during setup and the lift, but did not improve delivery consistently across both viewports. Kept the DOM version.

There were no partial or dropped updates during any repeat cut. The median of the per-cut 95th percentile intervals was 16.67 ms in the DOM and 8.33 ms on Canvas on both screens. The updated phone layout’s partials occurred at setup or during the lift. Expiry of the readout can still disrupt ambient animation. After the first hit Chrome dropped four updates in one desktop teardown and three in one phone teardown. After repeat hits there were no drops, but two phone teardowns bunched presentations 41.66 ms apart. GPU diagnostics under concurrent load also recorded long overlay waits after the readout was removed. First use and machine contention can still affect delivery.

A separate run with two consecutive two-card recaps recorded 1,096 full, two partial and zero dropped updates. In four paired three-press trials per action, rapid payouts went from 22 partials and one drop to 18 partials and zero drops. For advances, median paints fell from 394 to 210.5 and layout time from 20.02 to 15.59 ms. Partials increased from 19 to 29 (five to six flagged), with zero drops. Both builds recorded three flagged advance updates in the two trials with a warmed pointer. The lower layout and paint costs did not consistently improve advancement frame delivery.

## Grip damage and R&D trashes · December 16, 2026

- Played both seats through net damage from Urtica Cipher with partial prevention in Chromium and WebKit on [all 68 responsive cases](CHECKS.md#responsive-ui-checks). The Corp saw the exact public losses in order, including duplicates, with a Grip → Heap label. Neither the names of cards remaining in the grip nor individual hand positions were exposed. Checked the source, calculation, separate earlier hits, one and three lost cards, stationary recap, lethal damage without a card loss, modal dismissal and rotation. Checked artwork, fit and input during the effect. All 204 Corp presentations on `41886e4f` included artwork, even with a five-card history at 667 × 320 with safe insets. An earlier version ran out of room on a third rapid hit.
- Checked full prevention, core damage including the grip limit, and meat damage on both engines at 382 × 580, 568 × 320 and 1440 × 900. Repeated hits from the same source and duplicate titles also passed at 594 × 368 and 669 × 867. In a Chromium match at 1440 × 900 a Buffer Drive reaction returned a lost card to the Stack. The Corp could still read its name. The [damage event check](tests/ui/damageEvents.test.ts) covers a card that moves again in the same revision.
- Separately mounted the captions and recaps with long Runner titles in English and all 12 translations. Checked 320 × 568, 390 × 844, 568 × 320 and 667 × 320 with safe insets. Used the widest titles and longest words with varied damage header heights. A narrow recap can use one column. A short mat can use the gap between the decision and the tools. With no available room or a modal, the text receipt remains available. Only the geometry check covered all languages.
- Rechecked the Corp's R&D animations and compared each seat's Archives across the same 68 layouts. Checked private and public single trashes, mixed HQ/R&D sabotage, a four-card recap, agenda points, reduced motion and interruptions. A WebKit session stalled after 15 cases. Completed the remaining 14 and the two mixed-input Chromium cases on `48169844` with the complete assets. Replayed both damage seats on that build at 382 × 580, 568 × 320 and 1440 × 900 in both engines and 667 × 320 with safe insets in Chromium. No physical devices or screen readers were tested.

### Layout work when damage resolves

The first of three single-card reveals on `48169844` missed eight updates between 116 and 382 ms. The other two and all three two-card recaps missed none. Chrome repeatedly restyled over 500 elements while the hit was visible. Traced three independent sources of work.

- Both the log notice and the damage marker caused broad descendant style invalidation. Keep the notice priority conditions on the subject of `:has()` and inherit the visibility value. Apply this to the rewind, chat and join notices as well.
- When the event stream is readable, return before creating an unread notice. Previously the observer removed the notice as soon as it mounted. Verify that unseen events still accumulate when there’s no room for the stream.
- Mounting the hit and removing hand art directly under the table made Chrome reconsider adjacent siblings. A permanent parent for the out-of-flow effects keeps the board outside that sibling list. Only a lethal hit sets the damage color on the table. Each pulse and card uses its own damage type.

In the early diagnostic trace, combining the log and hit visibility changes cut eight large recalculations to two. The shared effects parent and local damage color eliminated the last two. The access beam accounted for 49 local SVG layouts (0.81 ms total) in the first single-card trace. These layouts were limited to the SVG.

Checked 26 combinations of dialogs and notices at each of the 68 viewport and input settings, using native dialogs, a manual popover and representative markup. Priority and inherited visibility matched the original rules. Separately, used live matches on all 68 layouts to confirm that two opponent actions grouped correctly on a compact or collapsed log. Dismissal, viewing the log, reading earlier entries, Latest and rotating the board preserved or cleared unread status as appropriate. No transient notice mounted over a readable log. On some layouts, capped the stream height to make a short history scrollable.

On the final `316d907e` build, repeated all 68 cases for mixed HQ/R&D sabotage, the three payouts and their undo, the advancement burst stopping before scoring, and both damage seats. Credit trails stayed inside the viewport and shared one effects parent. Checked that its damage region still fit the arena. All 204 Corp damage receipts showed the correct artwork. Verified net, meat and core pulse colors, including the core penalty, on the representative layouts above.

### GPU measurements on the complete build

Earlier measurements of the performance changes alone used a scratch server with a stale browser version in its manifest. Both builds could have shown a refresh banner. Repeated the comparison below with the matching manifest for each build and rejected any recording with a refresh banner. Used the same hardware, inputs and frame counting as the [earlier comparison](#hand-hover-and-repeated-actions--december-16-2026).

Arrows compare `d231eef6` and `316d907e`. Time columns give median work in milliseconds per interaction. Each frame count pools all trials in that mode. A flagged presentation is a subset of the partial or late column. No-update slots are excluded. Chrome for Testing 149 used the M3 Max with Metal compositing and rasterization enabled, 1482 × 861 at 2× scale.

#### Foreground

Stopped the foreground trials to avoid taking focus. Three pairs completed per preset, two with fresh input and one after a prior mouse move. A keydown canceled the last preview in one revised hover trial, which opened only four of five. The other five trials opened all five. Excluding the affected pair for hover and inspection leaves the overall partial, flagged and dropped counts unchanged.

| Action | Full | Partial | Flagged | Dropped | Layout | Style | Paint |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Hand hover | 536 → 540 | 1 → 0 | 1 → 0 | 0 → 0 | 1.6 → 1.4 | 61.8 → 18.5 | 18 → 3.3 |
| Regolith x3 | 393 → 428 | 16 → 12 | 11 → 5 | 0 → 0 | 32.8 → 18.4 | 68.5 → 63.8 | 15.7 → 15 |
| Advance x3 | 407 → 408 | 22 → 12 | 14 → 6 | 0 → 0 | 29.8 → 20 | 95.7 → 74.4 | 15.2 → 16.2 |
| Gain | 379 → 389 | 8 → 3 | 8 → 3 | 0 → 0 | 2.2 → 1.8 | 45.1 → 18.9 | 5.3 → 3.3 |
| Draw | 367 → 369 | 17 → 11 | 17 → 10 | 0 → 0 | 2.7 → 2.5 | 69.1 → 35.2 | 8.7 → 8.8 |
| Install | 369 → 374 | 21 → 7 | 19 → 6 | 0 → 0 | 6.6 → 5 | 89.3 → 41.2 | 11 → 11.1 |
| Inspect and back | 320 → 309 | 1 → 0 | 1 → 0 | 0 → 0 | 4.5 → 4 | 23.2 → 11.2 | 7.7 → 3.4 |
| Run HQ | 374 → 376 | 16 → 10 | 14 → 8 | 2 → 0 | 9.3 → 8 | 87.9 → 42.7 | 14.4 → 13.3 |

Total partial or late presentations went from 102 to 55, of which 85 and 38 respectively were flagged. Recalculations involving more than 400 elements went from 151 to zero. The median time from first press to the third confirmed revision in the DOM was essentially unchanged for Regolith (111 → 112 ms) and lower for advancement (128 → 100 ms).

In three additional damage trials, the single reveal had 1242 full, 12 partial or late (all flagged) and 7 dropped updates. The two-card recap had 1303 full, 1 partial (unflagged) and zero drops. All seven drops were in a roughly 65 ms gap near the end of one reveal. Chrome reported only compositor animation there, with no main-thread layout, script or paint, and no missing tiles. The cause remains unconfirmed. Neither interaction had a recalculation involving more than 400 elements.

#### Background

Ran full Chrome headless with a separate warmup game, then four matched pairs per preset, two cold and two warm. The first synthesized mouse move in a fresh renderer can still stall. All five previews opened in each trial. These are offscreen compositor timings. They cannot verify physical display timing.

| Action | Full | Partial | Flagged | Dropped | Layout | Style | Paint |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Hand hover | 718 → 712 | 9 → 5 | 9 → 0 | 0 → 0 | 2.2 → 1.3 | 63.9 → 18.3 | 19 → 3.4 |
| Regolith x3 | 529 → 524 | 29 → 16 | 8 → 2 | 0 → 0 | 30.4 → 11.7 | 62.9 → 46 | 15 → 12.3 |
| Advance x3 | 525 → 524 | 28 → 22 | 11 → 5 | 0 → 0 | 29.2 → 18.7 | 86.5 → 62.8 | 14.3 → 13.9 |
| Gain | 505 → 503 | 11 → 2 | 11 → 2 | 0 → 0 | 2.1 → 1.6 | 43.1 → 15.9 | 4.4 → 2.9 |
| Draw | 488 → 494 | 22 → 13 | 21 → 13 | 0 → 0 | 3 → 2.5 | 68.7 → 32.2 | 8.2 → 8.6 |
| Install | 493 → 502 | 20 → 4 | 19 → 4 | 0 → 0 | 6.4 → 5.2 | 82.7 → 40.3 | 10.2 → 10.3 |
| Inspect and back | 429 → 428 | 2 → 1 | 1 → 0 | 0 → 0 | 4.1 → 4.3 | 23 → 11.6 | 7.4 → 3.7 |
| Run HQ | 497 → 500 | 19 → 9 | 17 → 8 | 0 → 0 | 8.8 → 7.5 | 79.9 → 38.5 | 13.7 → 12.9 |

Partial or late updates fell from 3.24% to 1.69% and recalculations of more than 400 elements from 201 to zero. All remaining hover partials occurred in cold trials. Warm payouts had 12 → 1 partials and 4 → 0 flagged. Across all payouts, the median time from first press to the third confirmed DOM revision went from 121 to 99 ms (114 → 80 ms warm). A separate smoke test of the new default benchmark had one dropped update on a cold payout burst. These are local inputs and server acknowledgments.

In three damage sequences the single had 1225 full, 12 partial (all flagged) and 18 dropped updates. All 18 were in the first trial at +59–201 ms, before the flip started. Chrome marked these slots as backfilled. The trace included 1 ms of garbage collection, with no long script or layout to explain the gap. The late burst from the foreground trial did not recur. The two-card recap had 1294 full presentations, no partials and no drops. Neither action triggered a style recalculation involving over 400 elements.

## Hand hover and repeated actions · December 16, 2026

This section records an intermediate build. Use the [complete build measurements](#gpu-measurements-on-the-complete-build) above for the current foreground and headless results. The scratch manifest used here could have shown the refresh banner on both builds.

Ran the [gameplay benchmark](bench/play.mjs) on `d231eef6` and `f422a53b` with the same foreground Chrome for Testing, Apple M3 Max and 120 Hz display as the [prior profile](#rd-trashes-card-readers-and-the-live-decision-panel--december-16-2026). Verified hardware compositing and rasterization, a 1482 × 861 viewport and 2× display scale. Randomized and balanced the order of eight matched pairs per preset. Four pairs used a fresh window without prior input. Four moved the mouse once before recording. No cards were opened in advance. Used 350 ms of idle and recorded timestamps for each confirmed revision reaching the DOM. Each burst completed all three moves.

### What held up the next frame

- Thirteen of fourteen partial updates in the previous five-card hover samples were on the first preview. In a fresh renderer a synthesized mouse move blocked inside the macOS modifier-key lookup. Native sampling found the renderer waiting for system display and input services. Reproduced the wait by moving a plain box under the pointer in an otherwise empty document. The first main frame took 49.56 ms elapsed with 0.89 ms of CPU time. Repeating the change took 0.03 ms. Both builds still pay first-use costs, including audio activation on the first press.
- The hand glow repainted a blurred shadow throughout each lift. Transition completion remeasured both fans. Switch the shadow immediately, animate the lift and update only the moving card’s saved position. Mount previews at their final width and translate them to follow scrolling. A separate headless comparison of five hovers counted 115 → 20 hand-card measurements.
- Chromium's style invalidation trace associated adding feedback with wildcard descendants of `:has()` across the stylesheet. Changing just the four top-level rules had little effect. Narrowing the nested rules as well kept recalculations off unrelated controls. Removing overlapping SVG trails directly under the table caused two further broad recalculations after the last advance. A shared parent eliminated these in the controlled comparison.
- Replacing counter numbers and successive tallies relaid out the card stack. Keep both elements, contain layout in the tally, let one payment outline finish and measure click indicators before mounting feedback. This also keeps the tally current through an automatic pan on short screens.
- The earlier Run HQ change addressed two different parts of the transition. The English banner previously used PingFang SC for four spaces. Using Menlo throughout lowered the first layout peak. All 13 drops in that comparison came later, 180–357 ms after the benchmark mark. Replacing a height animation with a single resize and translations coincided with 19 → 5 document layouts and 12.03 → 5.37 ms of paint in the 150–400 ms window. The combined change was measured. Individual contributions to the frame count were not isolated.

### Matched GPU results

Counts below pool eight trials. Each partial or late update included a presentation. The flagged column counts the subset Chrome marked as affecting smoothness. Drops had no presentation. Counts include settling time. Time spent in layout, style and paint is the median per whole action in milliseconds. Arrows show the old and new builds in that order.

| Action | Full | Partial | Flagged | Dropped | Layout | Style | Paint |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Hand hover | 1435 → 1439 | 14 → 9 | 14 → 0 | 0 → 0 | 1.7 → 2.3 | 52.9 → 20.2 | 14.5 → 5.4 |
| Regolith x3 | 1050 → 1056 | 46 → 33 | 11 → 2 | 0 → 0 | 30.9 → 12.7 | 58.5 → 55.6 | 15.1 → 13.6 |
| Advance x3 | 1048 → 1050 | 51 → 40 | 17 → 8 | 0 → 0 | 26.6 → 18.4 | 74.9 → 61.6 | 12.1 → 13.6 |
| Gain | 1007 → 1001 | 19 → 7 | 19 → 7 | 0 → 0 | 2.0 → 1.8 | 39.2 → 18.7 | 3.7 → 2.9 |
| Draw | 979 → 979 | 43 → 28 | 40 → 27 | 0 → 0 | 2.8 → 2.5 | 72.5 → 27.2 | 7.7 → 6.7 |
| Install | 996 → 994 | 35 → 18 | 32 → 14 | 0 → 2 | 6.8 → 6.0 | 86.8 → 47.6 | 9.6 → 10.7 |
| Inspect and back | 853 → 853 | 10 → 2 | 6 → 0 | 0 → 0 | 4.3 → 4.4 | 22.8 → 11.5 | 7.0 → 3.9 |
| Run HQ | 997 → 1003 | 38 → 22 | 30 → 16 | 0 → 0 | 7.8 → 7.4 | 71.8 → 37.0 | 11.9 → 11.6 |

Across the eight interactions, recalculations affecting over 400 elements fell from 404 to zero. Warm hover had no partial updates on either build. All nine remaining partial updates came from fresh windows. Warm payout partials fell from 13 to 6 and the flagged subset from 4 to 1. The median time from the first pointer press to the third confirmed payout reaching the DOM went from 97.8 to 84.5 ms with warm input and from 123.5 to 120.0 ms with cold input. These are local timings, excluding display presentation.

Install still exceeded the 8.33 ms refresh interval when it processed the new board. That task lasted 24.8–36.1 ms before and 11.3–16.9 ms after. In two of the eight new trials Chrome reported one drop each during the first 65 ms. The table includes both. An unflagged partial update can still be perceptible.

### Responsive checks

- Exercised [all 68 cases](CHECKS.md#responsive-ui-checks) in Chromium and WebKit, including the ten Duo sizes, both primary pointers in mixed input, short landscape, safe areas and both hinge orientations. Checked hover, keyboard and pinned previews, the hand lift, drag cancellation, card selection, rotation, scrolling and updated notes and counters. WebKit touch hold used simulated pointer events and passed at 669 × 902 on retry.
- Ran the [rapid-action walkthrough](tests/audit/rapidActions.mjs) with extra observations. The same number remained on the card, the final change read `−3 ×3`, and there was at most one payment outline. When the final click panned the mat on short layouts the first version removed the tally early. After updating the live tally through the pan, all 68 cases passed. Checked undo, the stop before scoring an agenda, repeated tag removal and an ability at zero clicks. Repeated the walkthrough to check that all advancement trails shared a parent and remained inside the viewport. Caught overlapping trails in 67 of 68 cases.
- Checked guest sign-in and recovery, navigation, settings, the opponent hand modes, a grouped remote's install management, drag replacement and ordinary install, turns, inspection, Gain and a run with pass and jack out. Compared the old and new compact spacing. Used synthetic controls in the live panel for paired commands, choice badges on ice and an account conflict dialog. WebKit used mouse drag in touch contexts. Restarted one stalled WebKit run and completed the outstanding layouts. No physical devices were tested.

### Limiting style work in the decision panel

After the two install drops, further invalidation traces showed that inserting a log highlight made Chrome reconsider hundreds of unrelated descendants of the decision panel. Moving the scroll adjustment to a later callback merely delayed that work. The panel now exposes the log mode and presence of the subroutine picker it has already computed. In a separate install trace this lowered the total number of elements restyled, counting repeats, from 637 to 408 during the commit and 658 to 194 just afterward. Log and chat still anchor synchronously.

- Used the `48169844` browser bundle in disposable matches on all 68 layouts. Checked Inspect and Back, rotation, new chat messages while reading, resizing the feeds, following the latest entries, Gain, installing from hand, Run HQ and opening the log. Compared the state attributes with the original descendant selectors during updates. The full matrix used a scratch server with limited card art. Rechecked 382 × 580, 568 × 320 and 1440 × 900 on both engines with the checkout’s complete assets.
- On the same 68 layouts, ran the Last Word puzzle through an encounter. Selected and cleared rows, broke both subroutines, opened hints, stepped back, restarted and viewed the solution and its log. Checked that the subroutine picker and log states matched the original selectors throughout.

## R&D trashes, card readers and the live decision panel · December 16, 2026

- Ran [the responsive matrix](CHECKS.md#responsive-ui-checks) in Chromium and WebKit, including all ten Duo sizes, short landscape, folds, safe areas and mixed input. Used isolated two-seat matches. Checked one faceup R&D trash on access, one facedown R&D trash with three chosen HQ cards, four facedown cards together, and a stationary recap with reduced motion. Checked names, agenda points, the orientation of the cut, clearance from the controls and seats, the Runner’s projection and dismissal on Escape or rotation. The recap stayed clear of the hand. The large single reveal can temporarily cover it. On phone and desktop a subsequent credit action preserved the reading time, and input interrupted the effect.
- Separately tested long titles and agenda points in English and all 12 translations with the game font and placeholder images in Chromium and WebKit at 320 × 568, 382 × 580, 390 × 844, 568 × 320, 594 × 368 and 669 × 867. Very long names can replace a thumbnail with a striped or solid edge. Recaps page by visibility and fit, display at most 12 names and report the total. Older individual trash events without orientation keep their original effect.
- Held original image requests open during card and log previews and inspection in all 68 layouts. Checked the exact thumbnail, the switch to a decoded original without resizing the image, and a failed request falling back to the thumbnail. Used real clicks, taps and keyboard selection and simulated a held touch for the pinned preview.
- Checked long logs and chats across all 68 layouts, both at the newest entry and while reading history. Exercised card inspection, Back, Escape, interrupted slides, incoming messages, unread jumps, scroll limits, tablet rotation and divider controls where available. WebKit rounded the newest log position by up to one pixel. The log header stays still. Feed rows can move out of view as their space shrinks.
- Ran HQ into rezzed ice across all 68 layouts and checked both players’ turn banners. Passed priority, rotated ordinary touch windows and checked the Corp with reduced motion. Opened and dismissed card menus by context-menu event, hovered with desktop pointers and checked preview suppression with stacked tips and menus in both browsers.
- One Chromium check at 385 × 571 missed the single reveal on the preceding build. It passed on retry, eight more reveals and the final build. At 844 × 390 the test once timed out waiting for the initial board during a rebuild. All four trash cases passed twice there on retry. Traced another 78 single reveals across the Chromium layouts on the final build. All were still present when sampled and dismissed on Escape or rotation.
- The full 3,140-test suite passed at six concurrent files. An earlier concurrent run exhausted local PostgreSQL connections. Checked the release catalog, all translation packs and the production build. Device and fold checks used emulation. Physical phones and assistive technology were not exercised.


### Foreground Chrome profile

Compared three trials on the same fixtures as the [previous profile](#gpu-accelerated-chrome-gameplay--december-15-2026). Used Chrome for Testing 149.0.7827.55 at 1482 × 861, 2× display scale and about 120 Hz. Chrome reported ANGLE Metal on Apple M3 Max, with GPU compositing and rasterization enabled. The managed Chrome profile was untouched. The original build was `62efb3c2`. The common actions used `81a3b63a`. The final version `d231eef6` changes only the arrow in the heading of the new Archives animation.

Pooled compositor frame reports across trials, counting each requested refresh once. A partial or late presentation got an update. A dropped update had no presentation. These counts include settling time and do not measure the physical display. Layout counts and total layout time per trial are medians.

| Action | Full | Partial or late | Dropped | Layout passes | Layout (ms) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Idle | 362 | 0 | 0 | 0 | 0 |
| Hover over five cards in hand | 535 | 14 | 0 | 24 | 1.7 |
| Inspect a card and back out | 319 | 0 | 0 | 9 | 4.1 |
| Gain | 379 | 6 | 0 | 9 | 1.9 |
| Draw | 368 | 19 | 0 | 14 | 3.3 |
| Install | 372 | 15 | 0 | 19 | 5.7 |
| Run HQ into rezzed ice | 381 | 12 | 0 | 101 | 9.0 |
| Corp, three rapid payouts | 398 | 24 | 0 | 37 | 33.5 |
| One faceup R&D trash on access | 1239 | 4 | 0 | 14 | 6.7 |
| Four facedown R&D trashes from sabotage | 1464 | 9 | 0 | 20 | 9.6 |

- Inspection fell from 30 missed updates to zero, 51 layout passes to 9 and 19.8 ms of paint to 6.9 ms. The panel resizes once, and the adjacent feeds use translations. An incoming turn keeps its own log key when the previous turn leaves the window.
- Runs fell from 13 missed updates to zero. Median total layout fell from 19.6 to 9.0 ms and the longest individual layout from 11.66 to 3.15 ms. Chrome previously used PingFang SC for four spaces in an otherwise Menlo banner. After replacing them with em spaces, the whole string used Menlo. The median document layout count fell from 39 to 20. SVG roots accounted for 81 of the new 101 passes and about 2 ms together.
- The two menu and tip rules now pass visibility to the preview through a CSS variable. Across five hovers, median style time fell from 107.4 to 55.7 ms. Style updates affecting over 400 elements fell from nine to zero. Partial or late presentations rose from 5 to 14 in this sample. Gain, Draw, Install and Run still had some broad style updates. All 24 partial or late presentations during the rapid payouts were in the first quarter second.
- The initial Archives version used Lucida Grande for the arrow in the heading. Its longest layout reached 18.1 ms on a single trash and 51.3 ms on a group. Those three trials dropped 23 and 11 updates respectively. The final arrow is a static shape. With that change the longest layout was 2.6 ms for the single reveal and 4.3 ms for the recap. Neither dropped an update. Measured each new effect through the end of the flight plus 220 ms. The previous profile recorded shorter animations, so the frame totals cover different intervals.

## GPU-accelerated Chrome gameplay · December 15, 2026

Used [the gameplay benchmark](bench/play.mjs) on build `62efb3c2` with a foreground Chrome for Testing 149.0.7827.55 window at 1482 × 861 CSS pixels, 2× display scale and about 120 Hz. Chrome reported ANGLE Metal on an Apple M3 Max with GPU compositing and rasterization enabled. The regular managed Chrome profile was untouched. The game kept its tinted match dialogs.

Frame counts pool three runs. Chrome can present the compositor update without a fresh main-thread update. The partial column includes those cases and late or dropped forks with a presentation. Dropped means no presentation for the reported update. Counts are per renderer refresh with an update requested, including a settling period after each action. They are not optical measurements of the display. Layout and style are medians for the whole action window.

| Action | Full | Partial or late | Dropped | Layout passes | Layout (ms) | Style (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Idle | 360 | 0 | 0 | 0 | 0 | 1.6 |
| Hover over five cards in hand | 547 | 5 | 0 | 25 | 2.0 | 107.4 |
| Inspect a card and back out | 292 | 5 | 30 | 51 | 8.5 | 22.2 |
| Gain | 376 | 8 | 0 | 9 | 2.2 | 46.4 |
| Draw | 369 | 19 | 0 | 14 | 3.4 | 75.9 |
| Install Daily Casts | 368 | 20 | 0 | 20 | 6.2 | 97.7 |
| Run HQ into rezzed ice | 358 | 21 | 13 | 98 | 19.6 | 93.2 |
| Corp, three rapid payouts | 398 | 17 | 0 | 60 | 36.1 | 69.4 |
| Corp, one faceup R&D trash | 707 | 6 | 0 | 36 | 10.9 | 69.4 |
| Corp, four facedown R&D trashes | 704 | 11 | 1 | 41 | 15.2 | 89.5 |

- Used separate live fixtures for the Corp rows. On the [24-card board](bench/table.mjs), three presses on Regolith spent all three clicks. The first 250 ms accounted for 21–23 ms of layout. On a second board, paid to trash Regolith on access or used Chastushka to sabotage four cards from R&D. Both seats saw the paid trash. Only the Corp received the four sabotaged identities. These timings cover the existing animations.
- Making the [decision panel](ui/table/panelMotion.ts) resize instantly in the same build cut inspection from 51 to 5 layout passes and 30 to zero dropped frames across three runs. Two runs with a 10 px slide and fade at the original duration also took 5 passes and had 218 full, 1 partial and zero dropped frames. Median paint time fell from 19.8 to 6.9 ms. Excluded a run with a different viewport and idle drops. The prototype settles the layout immediately, so adjacent chat and log panes can jump. It was only a profiling experiment.
- Starting a run forced a board layout of up to 11.7 ms against an 8.3 ms frame interval. A separate stack trace placed the flush at the [run marker’s geometry read](ui/table/RunTracer.tsx). In one run, 59 of 99 layout passes were confined to SVG roots and took 1.5 ms together. Skipping the [uplink](ui/table/runUplink.ts) animation with the panel resize already disabled reduced the count from 99 to 43. Reducing the initial synchronous work is a better target than eliminating those small passes.
- Across five hand hovers, a median of 9 style updates each touched more than 400 elements. In two fresh loads with the six `body:has(...)` rules for dialogs and notices omitted, that count fell to zero. Total style time dropped from 107.4 to 69.1 ms. Layout stayed at 25 passes. Test moving visibility state to the affected overlays, preserving their behavior while dialogs are open.
- Gain, Draw and Install still had broad style recalculations. Disabling four other selectors named in Chrome’s invalidation report also failed to isolate the cause. These controls had occasional partial presentations but no fully dropped updates in the baseline runs. The experiments kept the shipped UI unchanged. Results cover this desktop and these fixtures only.

## Reading cards during trace bids · December 15, 2026

- Both seats passed the Winchester trace on build `62efb3c2` in all 68 emulated Chromium and WebKit layouts, including every Duo configuration, short landscape, safe areas and mixed input. Inspected duplicate cards, rotated ordinary touch windows with the reader open, opened the full card, dismissed it, checked the adjusted bid, submitted it and matched with the reader open. The reader cleared on resolution. Physical phones, native screen readers and independent translation review remain untested.
- At 320 × 568, the reader’s scrollable rules area grew from 18 to 88 pixels. At 382 × 580, 382 × 618, 385 × 571 and 385 × 609 it now measures 93, 109, 89 and 105 pixels. Both seats could read at least three complete lines of Fermenter and scroll to the last line. At 375 × 667, six lines fit. Verified touch scroll in Chromium and Page Down in WebKit wherever the rules overflowed on these six sizes.
- The bid controls stayed in place. The reader briefly hides the cards on the mat in portrait up to 679 pixels tall. The mat stays mounted, including its scroll position. On an earlier build, revealing a hidden card moved the mat by up to 12 pixels at 375 × 667. Skipping that reveal fixed the shift.
- The build, type and language checks, release history and 28 board, card intent, choice label and trace bid tests passed. Restarted the local game and verified its health, browser bundles and release highlights on `62efb3c2`.

### Match dialog backdrops

On the same build and [populated board](bench/table.mjs), alternated the old 78% navy tint with 6 px blur and the current 88% tint without blur. Checked the computed backdrop filter and opened and closed the Match menu five times per sample in headless Chromium at 1440 × 900. Across three pairs, the median 99th percentile animation callback interval fell from 50.0 to 16.8 ms. These timings cover the menu cycles and exclude the rest of the match. Physical GPU frame delivery was not measured.

## Repeatable board actions and local rendering · December 15, 2026

- The build, type and translation checks and release history passed. All 3,139 tests passed on a full rerun after a guest registration request hit a connection reset during the concurrent checks. Restarted the local game and verified its health response, HTML, JavaScript, CSS and live release highlights for `a3080bef`.
- On build `2a9891fb`, the [rapid-action walkthrough](tests/audit/rapidActions.mjs) passed in all 68 emulated layouts. Held the first move until all presses arrived. Checked three credit payouts, individual Undo, stopping advances when Score appeared, removing the final tag without drawing, and spending counters from the board and the encounter panel with no clicks left.
- At 382 × 580, 568 × 320 and 1440 × 900 in both browsers, reordered and delayed the receipt or board update by 300 ms. Checked Undo after each payout, repeated keyboard Gain and Remove a tag, exhausting counters and repeat advances on an unrezzed asset. An extra touch on the new Score or Draw control did nothing, even when WebKit reported a fresh tap. A later deliberate Score succeeded. An agenda offering both Score and Advance kept the remaining click.
- All 68 layouts passed trace bidding by both seats, shortcut hints, opening the log by button and keyboard without losing the bid, inline inspection, rotation, full-card inspection and dismissal. Holding C, Enter or Space still made only one move on desktop. During a trace, the existing inline reader has less than a line of space at 320 × 568, 382 × 580, 382 × 618, 385 × 571 and 385 × 609. The full card and bid controls remained reachable.
- Compared temporary render counters with `25869cd2` on the same 24-card board in Chromium at 1440 × 900 and 390 × 844. Opening or closing the menu went from rendering all 24 cards to skipping the mat, rail and decision desk. Selecting one card or backing out rendered one tile. Three payouts went from 162 card renders to 13 tile renders. The lightweight components that bind cards to the current decision still ran 90 times in that burst. Counts vary with arrival order.
- In a separate 1440 × 900 trace with four ice and three programs, hand rectangle reads during three payouts fell from 114 to 42 and server dimension reads from 483 to 342. Three opens and closes of the hand viewer went from 318 hand-related geometry, style and animation reads to zero. Native dialog layout still ran.
- Reran rapid actions on `a3080bef` in all 68 layouts, including short landscape and every Duo configuration. Checked 51 compact menus and 17 Match dialogs, their tinted backdrops, transparent card menus, Escape, rotation where emulation supported it and a subsequent burst. Used right-click on desktop and Shift+F10 on touch layouts. Chromium at 594 × 406 timed out on a second encounter ability during concurrent runs and passed in isolation.
- On `2a9891fb` and `a9270b64`, all 68 layouts passed hand fit settings, the hand viewer, fan lift, rotation, ice installation, replacement counter badges, click and balance pulses, Undo, reduced motion and rig reordering. Retried a missed badge at 568 × 320 in Chromium and a page load at 667 × 375 in WebKit. Both seats’ draws and anonymous moving card backs passed at 320 × 568, 568 × 320 and 1440 × 900 in both browsers with the active page in front.
- In all 68 layouts on `a9270b64`, the server panel ignored decorative effects but still measured a change to the panel in the same batch. At 568 × 320 and 1440 × 900, a fading ripple went from 114 server dimension reads to zero.
- The program installation walkthrough passed all 68 layouts across `a9270b64` and `a3080bef`. Checked disabled reasons, card menus, review, installation from hand and host, replacement choices, memory preferences, rotation and desktop drag. Six payment and eight hosted-card scenarios also passed at 390 × 844, 568 × 320 and 1440 × 900 in Chromium. For the hosted-card check on small touch screens, waited for the tap guard before doing a different action in the same spot.
- WebKit used mouse drags. These checks used emulated devices and did not cover native long presses, physical GPU frame delivery or independent translation review.

### Populated table benchmark

Alternated `25869cd2` and `a3080bef` in [headless Chromium](bench/table.mjs) on the same Mac. These are medians of three runs per build after the other browser checks ended. Script, style and layout times cover the whole sequence. Frame intervals are gaps between animation callbacks.

| Viewport | Sequence | Script + style + layout (ms) | Layout passes | 95th percentile interval (ms) | 99th percentile interval (ms) |
| --- | --- | --- | --- | --- | --- |
| 1440 × 900 | Menu ×5 | 102.7 → 94.2 | 17 → 17 | 41.8 → 16.6 | 50.1 → 17.5 |
| 1440 × 900 | Inspect and back | 42.1 → 42.0 | 55 → 55 | 10.0 → 9.2 | 33.2 → 10.3 |
| 1440 × 900 | Payout ×3 | 109.0 → 95.7 | 64 → 56 | 9.8 → 9.0 | 16.7 → 10.3 |
| 390 × 844 | Menu ×5 | 114.2 → 104.8 | 51 → 51 | 9.5 → 9.8 | 10.2 → 10.3 |
| 390 × 844 | Inspect and back | 39.9 → 37.8 | 55 → 55 | 9.5 → 9.7 | 10.2 → 10.4 |
| 390 × 844 | Payout ×3 | 110.5 → 103.3 | 58 → 52 | 9.8 → 10.1 | 16.6 → 16.2 |

Five menu cycles used 28.8 → 13.6 ms of script on desktop and 29.9 → 16.2 ms on the phone. Menu style time rose from 71.4 to 78.2 ms and 79.0 to 83.3 ms respectively. Desktop match dialogs now use the phone’s tinted backdrop without a viewport blur. Phone callback intervals changed little. Resizing the decision panel during inspection still required layout.

## Rapid credit actions and board performance · December 15, 2026

- The build, release history, language and type checks and all 3,137 tests passed. Verified the local server’s build, bundles and release highlights after restarting it.
- On final build `da26cce4`, opened the match log, dismissed it and took three payouts in all 68 layouts. Checked the compact menu, Servers shortcut where shown, rain pausing behind dialogs, desktop hand and card dimensions and reduced motion. All 138 highlights in the 23 visible recent logs used opacity and left the text and controls uncovered. Opened and closed Warehouse raid details and took two credits in all 25 short Heist layouts.
- At 568 × 320, Chromium sometimes counted an immediate tap on the card after Escape as the second tap on the menu. The guard rejected it and the next tap. The burst passed when it started with a fresh tap count, including a retry after 360 ms in both browsers. The protection against carrying taps from other controls remains in place.
- In all 68 Chromium and WebKit layouts, pressed a rezzed Regolith three times for 9 credits, undid each payout, then pressed Gain four times with three clicks left. The fourth press did nothing. Checked triple Smartware deposits, Undo and repeated Gain as Runner. The original desktop build took only one payout. On builds `ae0a8f17` and `6f9088f3`, the median time from first input to third board update under concurrent local test load was 162 ms in Chromium and 172 ms in WebKit.
- Delayed both the board update and the command acknowledgement in separate runs. Checked competing tabs, depletion, a pending Rez, held keys, deliberate keyboard repeats after Undo, reduced motion and rotation. WebKit can treat successive taps as separate first taps after Rez. On 568 × 320 and 812 × 320 in both browsers and Chromium’s safe areas at 667 × 320 and 933 × 392, End turn moved the card’s center off the mat. The third payout and Undo worked, but its floating counter badge was skipped.
- Checked hand lift, preview, the original hit area, selection, drag cancellation, ice installation and rig reordering. Checked live pointers for both seats and a spectator, overlapping dots, rotated ice, Flip, focus, touch, privacy and motion preferences. All 68 passed. Retried a motion toggle, a WebKit launch and two taps at the edge of a card using the exposed strip. WebKit used mouse drags and touch selection. Repeated representative desktop and phone sizes on `6f9088f3`.
- Both seats completed a trace and used the card reader in all 68 layouts on `6f9088f3`. Checked the Runner highlight, bid adjustment, full card, Escape, rotation, matching with the reader open and clearing on the next decision. At 320 × 568, 382 × 580, 382 × 618, 385 × 571 and 385 × 609 the inline rules still fit less than a line during a trace. The full card remained reachable.

### Local animation measurements

Compared three runs of the original `f52b04da` sources and build `da26cce4` per viewport in headless Chromium on the same Mac, without CPU throttling. Both used Steady speed, animated rain and the same cards, fonts and board dimensions. Sent three confirmed payouts from the test seat at the same intervals on both builds so missed inputs could not affect the comparison. Chrome’s Performance metrics cover approximately 2.6 seconds per run.

| Viewport | Median combined style and layout time | 99th percentile animation frame interval | Longest interval |
| --- | --- | --- | --- |
| 1440 × 900 | 156 → 61 ms | 16.7 → 10.2 ms | 33.3 → 10.3 ms |
| 390 × 844 | 144 → 80 ms | 16.7 → 10.1 ms | 25.1 → 16.7 ms |

The median frame interval stayed at 8.3 ms. A warm desktop trace went from 19 layouts to zero across six hand sweeps and from 140–141 to zero across ten received pointer movements. Chromium reported active transform compositing for the moving dots. Rig dragging already used a transform. Frame intervals measure animation callbacks. Physical devices, displayed frames and production latency remain untested.

## Admin lists and live activity · December 15, 2026

- The build, release history, language checks, 43 focused tests and all 535 server tests passed. After sharing the 15-minute window with multiplayer, repeated the directory, tooltip and timer walkthroughs in both browsers at 320 × 568, 568 × 320 and 1440 × 900 on final build `a9cb6536`.
- On browser build `d4916578`, checked search, filters, sort order, result counts, reset, page jumps, empty lists, refresh and return to the selected row in all 68 Chromium and WebKit emulations. Checked user histories, report closure, live and replay links, rotation, Back, Forward, reload and fresh tabs. Fixed dropdown options crossing a stacked hinge or the bottom safe area. Three Chromium timeouts and two database connection failures passed on retry.
- Checked live, replay and history tooltips by touch, hover and keyboard across the same layouts. WebKit on Mac used Option–Tab to focus buttons. Triggered the minute timer to verify that fresh activity could bring a game from a later page to the top, preserving a search draft and leaving a focused result alone. Compared the player count and clock with the multiplayer listing. Two Chromium desktop runs hit the local connection limit and passed separately.
- Across the initial and compact layouts, all 68 passed the admin access and playback walkthrough. Checked guest and player restrictions, role removal, long names, report details, missing recordings, recorded moves and silent live viewing. Physical devices and screen readers remain untested.

## Playmat picker wording · December 15, 2026

- Opened guest Settings and My profile → Personalize in all 68 emulated Chromium and WebKit layouts. The explanation stayed readable through rotation. Plain removed the artwork on the guest’s match board. Checked both seat previews, Save, Cancel and reload in the profile editor.
- Checked all 12 translations in both pickers at 320 × 568, 568 × 320 and 1440 × 900 in both browsers. The sweep spanned builds `d28050b3` and `d4916578`. Checks interrupted by timeouts and the build change passed on retry. Physical devices and native screen readers remain untested.

## Independent seat and spectator access · December 15, 2026

- On browser build `26094f51`, all 68 emulations passed the animated and reduced-motion setup checks and the invite-only navigation walkthrough. Checked both seat choices and all three audiences, hidden-card permissions, rapid changes, focus and rotation. Fixed the title overflowing on short landscape screens. Checked all 12 languages on both short phone orientations. Pasted a spectator invite, used Back and Forward, reloaded and dismissed chat. The host's own spectator link returned to their seat.
- The build, release history, language checks and 50 server tests for rooms, chat, viewing, presence, pointers and the directory passed. Checked saving across replicas, rejected permissions, stale consent, restricted viewing with public seats, rotated links, revocation and rematches. Older server behavior was simulated with stored records and legacy requests. Two server versions were not run together.
- Across builds `77aadadf` and `26094f51`, created a public room with link-only viewing in all 68 Chromium and WebKit emulations. Copied the player and spectator links separately, including manual copying after clipboard denial. Joined from the directory, sent spectator chat, readied both seats and followed the deal. Checked that the player link could not open the board and the spectator link reopened it. Three WebKit tablet runs timed out during the rebuild and passed on retry. At 594 × 406 in Chromium, scrolling the listing to the center brought its bottom border fully into view.
- At 320 × 568, 568 × 320 and 1440 × 900 in both browsers, reopened older setups that paired public seats with a restricted audience. Verified that wider hidden-card access stayed off. Also checked cancellation, saving and the pointer default. Physical devices and screen readers remain untested.

## Multiplayer menu motion · December 15, 2026

- The build, release history and language checks passed. On browser build `9a7809d2`, opened and dismissed room settings as a waiting spectator and in a live match as a player and a spectator on all 68 emulations. Checked opening and closing transitions, pointer status and focus return with the top bar and compact menu.
- Quick setup passed on all 68 with motion on and off. Checked both editors, side selection, nested format rules and cards, switch travel, resizing around spectator options and warnings, rapid reversals and rotation. Dismissed by Done, Close, Escape and the backdrop. An early card dismissal timed out once and passed with a longer wait.
- Repeated the saved room setup, pointer consent and deal walkthrough on all 68 Chromium and WebKit emulations with reduced motion. Checked translated controls on the setup screen, in both editors and at Ready in all 12 languages at 320 × 568 and 568 × 320.
- In both browsers at 568 × 320 and 1440 × 900, delayed room creation and pressed Escape. The player entered the created room whether the reply arrived during or after dismissal. Canceling before submission still left saved settings unchanged.
- At those sizes and 320 × 568, changed the system motion preference during opening, dismissal, switching and warning transitions. Fixed a backdrop that briefly kept fading. Also checked the game's saved Reduce motion preference with system motion enabled.
- Recorded a local multiplayer game with synchronized player and spectator views and a separate walkthrough of the menus. Physical devices, screen readers and animation frame rates remain untested.

## Multiplayer room setup and live pointers · December 15, 2026

- The build, release history, language checks and all 530 server tests passed. On browser build `49c04872`, the room walkthrough passed on all 68 Chromium and WebKit emulations with disposable accounts. Checked room creation, the two settings dialogs, all four seat and spectator choices, hidden-card permissions and warnings, decklists, pointer and chat switches, focus return, dismissal and rotation. Checked room settings in the directory, waiting room and live match. Both players reviewed sharing and readied up for a real deal.
- Reopened a saved setup in a fresh browser session. The name reset, pointers stayed off and the other choices carried over. Canceling preserved the saved setup. A public room retained the previous invite-only audience. At 320 × 568, 568 × 320 and 1440 × 900 in both browsers, simulated a failed settings read and retried with an older setup. Its private seats and closed spectator feed remained intact. Only the new room enabled pointers. Checked the form, both editors and Ready in all 12 languages on both short phone orientations.
- All 68 emulations passed the live board walkthrough with two players and a public spectator. Checked server labels, rotated facedown ice, the rig, both dots on one target, Flip, keyboard focus, mouse hover and touch. The overlay left controls usable. Hand focus cleared the dot and the spectator sent no pointers. WebKit at 382 × 580 needed a retry after the layout settled.
- Checked dropped updates and expiry at 568 × 320, 1440 × 900 and in mixed-input Chromium. Also exercised a phone and desktop at the same table, rotation with a dot on a facedown root card, a hand drag, reconnect and a board revision. Physical devices, pens, screen readers, independent card sorting and collapsed duplicate stacks remain untested.

## Replay recovery after a browser update · December 15, 2026

- On the previous build in both browsers at 568 × 320, a failed replay dropped the bookmark and the dismissed update notice stayed hidden. Tested browser build `65c76a8b` with real accounts, matches and replay links. Simulated different server builds and unreadable replies at the socket boundary. The build, release history, 12 language packs, 45 replay and route tests and 80 related integration tests passed.
- All 68 Chromium and WebKit emulations kept personal and admin bookmarks, a changed perspective and the shared link key through an automatic reload. Compatible recordings opened without a reload. Checked a second failed load, a denied perspective, an unreadable move on the current build, malformed and unsupported imports, and the Refresh button in Economy, Export and Watch solution. Tried the previous-move bookmark on 13 layouts and rotated the 320 × 568 phone.
- At 568 × 320 and 1440 × 900 in both browsers, blocking session storage or opening a dialog with a draft prevented automatic reload. Manual refresh recovered the bookmark. Four Chromium Duo checks timed out in Match history and one WebKit translation run logged an interrupted account request during reload. All passed on retry.
- Checked all 12 translations of the manual fallback at 320 × 568 and 568 × 320 in Chromium and WebKit. Physical devices, native screen readers and a live production rollout remain untested.

## Shared effect links and uninterrupted sabotage · December 15, 2026

- Read 3,851 positions across 86 local game histories, including branches. Repacked and restored 11,553 viewer boards. Their log messages, events, resources, stat changes, clicks and placements were unchanged. All 73 resumable local games passed recovery checks. The strict log audit passed for 176 games and all four views of 44,128 decisions. The build, 528 server tests, 12 language packs and release history passed.
- Repeated 56 replay and recovery tests on the final build. Compared 12 manual-payment games with uninterrupted play after every decision and checked all 2,260 replay frames. On browser build `1c115a15`, loaded Regolith and took two successive payouts on all 68 layouts. All 204 badges appeared and the 136 replacements resumed within 0.06px and 0.001 scale. Reduced motion cleared them.
- Confirmed sabotage with two cards from HQ and two from R&D on all 68 layouts. All four flights completed for both seats. Only the Corp saw the HQ faces. WebKit previously stopped within five frames on short landscape phones. On 568 × 320 and 594 × 368 in both browsers, checked successive one-pixel scrolls, a 24px scroll, Shift acceleration and reduced motion before and during the flight. A one-pixel upward scroll can be indistinguishable from browser clamping when the range shrinks. The next pixel cancels the flight. Eighteen layouts hit the local request limit and passed with fresh servers.
- In all 68 emulated Chromium and WebKit layouts, installed Hush on Palisade and moved it to Vertigo. Both seats saw two flights and could open and close each receipt. Only the Corp saw the hidden ice’s name. Checked strength, counters, subroutine changes, suppression, hand and memory limits and payment details. Chromium timed out at 320 × 568 and 568 × 320 during the stat check and passed both on retry. Checked translated receipts and hidden targets in all 12 languages at 320 × 568, 568 × 320 and 1440 × 900.
- In all 68 layouts, the hand-limit trail started from the exact core damage receipt after Light the Fire! left play. Changing just the receipt ordinal kept the name and limit animation without a trail at 390 × 844, 568 × 320 and 1280 × 720 in both browsers and with Chromium’s 390 × 844 safe areas.
- The browser checks spanned successive builds. An older client rejected a new replay link. With the final browser bundle, both seats replayed sabotage and rewound mid-flight on both short landscape sizes. Repeated the live confirmations there and at 382 × 580. All three WebKit clamps let the flights finish. Scroll probes changed the mat’s scroll position programmatically. Physical devices and native screen readers remain untested.

## Recorded changes on the board and in the match log · December 15, 2026

- Rezzed Regolith Mining License and took credits twice in quick succession in all 68 emulated layouts. All 204 credit badges appeared. All 136 replacements resumed within 0.06px of the previous rise and 0.001 of its scale. Reduced motion cleared the effects. Repeated three advances in both browsers at 382 × 580, 568 × 320, 669 × 902 and 1280 × 720. All 12 visible replacements matched within the same bounds. Four final badges were offscreen. Two copies of Cezve with different balances refilled separately in the rules test.
- Rechecked HQ double access, slide interruptions, breaking during rez and rewinding at 390 × 844, 568 × 320 and 1280 × 720 in both browsers. Across 24 turns the card center moved at most 0.016px at the midpoint. Stealing or paying to trash at 28% and 68% preserved the visible side within 0.29px in all 24 cases. All 24 panel changes preserved the current height and top. All eight immediate installs and interrupted discards passed at 1440 × 900, 568 × 320, 594 × 368 and 669 × 867.
- Compared feedback before and after the ledger change across 176 games. Hand and deck pulses and counter amounts on active cards were preserved. In 188 views, a shuffle or return kept its deck pulse without a generic count label inferred from the two boards.
- Compared the recorded changes with all four views across 44,128 decisions in 176 games. Removing an advancement receipt failed the audit and produced no invented counter animation. Petty Cash from Archives recorded both the click spent and the click refunded. The final build, all 528 server tests, the language checks and the release history check passed. All 73 local saves could resume.
- Observed live Runner animations on all 68 emulated layouts in Chromium and WebKit. Pharos went from 5 to 10 strength. Envelopment gained power and later lost a counter and a subroutine. Light the Fire! disabled and restored the root card. Marrow increased both hand and memory limits. The hand limit rose by 2 overall, then fell by 1 on the next core damage. Repeated rapid moves at a slower pace where a later move interrupted the animation.
- Rejoined both seats, followed card links, expanded and collapsed receipts in the full and recent logs where available, and searched in Detailed log. Marrow’s install raised the hand limit to 8. Separate damage entries lowered it to 7 and 6. Only the Corp could find Offworld Office under Light the Fire! or Urtica Cipher under Mitosis. Rotating the 320 × 568 phone with timestamps on kept the receipt open. Chromium timed out at 594 × 368 and 667 × 375 and passed both on retry.
- Checked the stat labels, source names, hidden targets and widths in all 12 translations on both browsers at 320 × 568, 568 × 320 and 1440 × 900. Physical devices and native screen readers remain untested.
- Focused UI tests checked that a missing decision can change the range of a strength roll or advancement pulse without changing the amount recorded for the last move. Gaining and spending a virus counter kept both captions with no net counter roll.
- Watched Hush install on Palisade and move to unrezzed Vertigo from both seats across all 68 emulated Chromium and WebKit layouts. Each seat showed exactly two host animations. Expanded and collapsed both receipts and checked their widths. Both seats saw HQ ice 1 on the install and R&D ice 2 on the move. Only the Corp saw Vertigo’s title. This walkthrough used English and did not cover physical devices.
- Engine tests verified the exact copy and destination for a Muse install and a restored trojan move. Also checked Hush’s effect on variable strength and subroutines, two copies of Leech, Devil Charm after removal and restore, and a private advancement requirement. Pelangi’s subtype choice stayed separate from Direct Access suppressing the identities.

## Sources and nested actions in the match log · December 15, 2026

These checks use the emulated layouts above. Physical devices and native screen readers remain untested.

- Audited 44,300 decisions in 176 games from all four viewpoints. Covered all 27 board event kinds, 10 detail kinds and 5 resource kinds. Deliberately dropped causes and action links, changed a result and inserted private identifiers to verify rejection. Checked the source of each instruction and payout from two identical pieces of ice after a private selection.
- Resumed during a tag removal before Piranhas was rezzed and during payment to steal Bellona from R&D. The first card was known only to the Corp and the second only to the Runner. Later reveals left earlier records private. All 73 local saves passed. The build, language and release history checks passed. All 528 server tests passed on rerun after a guest request hit a broken pipe and the historical comparison was updated to exclude the new fields from the old hashes. Current boards still matched exactly after each restore.
- Rejoined both seats in Chromium and WebKit on all 68 layouts after Sudden Commandment played Mitosis. The play named Sudden Commandment. The installation and advancement each named Mitosis. Opened and collapsed the advancement in the full log and the recent log where visible, inspected linked cards, dismissed them with Escape, turned on Detailed log and searched for the source and target. Only the Corp could find or inspect Urtica Cipher. The Runner saw a facedown card in Server 1. The entry stayed open when rotating the 320 × 568 phone with timestamps on.
- Advanced Pharos three times and rezzed Envelopment. The strength increase and the later loss of a subroutine each had a separate, inspectable line. Three basic credit gains shared a caption without a redundant disclosure. A regression test varied the strength and subroutine count while removing an unrelated virus counter from the same copy.
- After fixing a clipped advancement term in Catalan with timestamps on, repeated the walkthrough in English and checked the Catalan term on all 68 layouts. Its count stayed beside the first line. Hover or tap opened the definition and Escape closed it without collapsing the entry. Chromium timed out tapping the term at 768 × 1024 and passed on retry. Both seats’ captions, card names, private details and widths passed in all 12 translations at 320 × 568, 568 × 320 and 1440 × 900 in both browsers.
- Saved and resumed during The Class Act’s private selection for a Workbench draw and during prevention of Backup damage. Both players’ records kept the original system card and the link to its announcement. Only the Runner saw the previewed cards. Also checked rule attribution in older raids without physical systems and restoration of a basic credit gain and a full-break refund.

## Linked payments and hosts in the match log · December 15, 2026

These checks use the emulated layouts above. Physical devices and native screen readers remain untested.

- Audited 44,300 decisions across 176 seeded games for all four viewers. Checked the number and roles of direct trashes for each completed resource payment and compared receipts in full and clipped log windows. In a separate restore check, an HQ selection saved without an action reference kept its choices and completed with individual trash entries. All 73 local saves passed. Tests also covered interleaved bank deposits and two identical gains with only one marked as a full-break reward.
- On all 68 layouts, both players expanded the cost of trashing Manuel Lattes de Moura in the full match log and in the recent log where visible (23 layouts). AU Co. gained a counter after each HQ selection. The completed action showed the two HQ charges together while both counter gains stayed separate and in order, at 1 and then 2 total. Inspected both sources, closed each card and checked the payment stayed expanded. Only the Corp could inspect Hedge Fund and Petty Cash. Detailed log and search kept that distinction. Two Chromium Duo walks and both Chromium translation walks timed out during concurrent checks and passed on retry.
- In all 12 translations, expanded and collapsed the HQ payment from both seats at 320 × 568 and 568 × 320 in Chromium and WebKit. Checked the caption, headings, both source names and amounts, and who could see the trashed card names. Inspected Sebastião from each translated table. With timestamps on in English, rotated the phone and returned to portrait without closing the payment details.
- At 390 × 844 and 1440 × 900 in Chromium, opened the Runner’s match log during the Corp’s two HQ selections to trash Manuel Lattes de Moura. After the first selection it still showed the pending payment and an anonymous trash. After the second, the log grouped the payment with the completed action. The credit tooltip opened on tap and hover without closing the payment details. A fresh Runner tab at 390 × 844 showed the same result and kept both HQ cards private.
- Installed two copies of Botulus in multiplayer, one on rezzed Palisade at HQ, ice 1, and one on unrezzed Vertigo at R&D, ice 2. Expanded and collapsed both entries from each seat on all 68 layouts in the full log and all 23 with the recent log visible. Both players could inspect Palisade. Only the Corp could inspect Vertigo or find its name in search. Both saw the same positions. Hovered or tapped the hosting, server and ice terms. Installed The Artist on Hackerspace and inspected the host beneath the two discounts. Escape left the receipt open.
- Checked both seats’ host names and positions in all 12 translations at 320 × 568 and 568 × 320 in both browsers. The 320 × 568 Russian check in Chromium timed out while scrolling and passed on retry. Rotated with timestamps and the receipt open. Repeated the English and Japanese checks at 390 × 844 and 1440 × 900 in both browsers after separating the shorter inline text from the board announcement. A replay test confirmed that swapping and rezzing the host preserved its earlier position and visibility for both players and spectators. No root-host example was exercised.

## Expanding the cost of trashing a resource · December 15, 2026

- In multiplayer, trashed Manuel Lattes de Moura at threat 3 and checked both seats on all 68 emulated layouts. Included the recent log on all 23 layouts where it was visible. The completed action appeared once. Its cost was 1 click, 2 credits and 2 cards from HQ. Expanded the table and inspected both sources. Sebastião Souza Pessoa and Manuel each required 1 card. Only the Corp could inspect Hedge Fund and Petty Cash in the private section. Closing a card kept the receipt open. Tested collapsing, Detailed log and search. Both players could search by Sebastião. Only the Corp found this action by searching for Hedge Fund.
- In all 12 translations, checked the headings, amounts and links in both browsers at 320 × 568, 568 × 320 and 1440 × 900. Included the desktop recent log. With timestamps on at 320 × 568, the headings wrapped, the Corp could scroll to the payment cards and the entry stayed expanded after rotating and returning to portrait.
- In Chromium at 390 × 844, checked the Runner’s view before and between HQ selections. The log showed an unfinished payment and then one anonymous trash until the second selection completed the action. Tapped the credit tooltip without collapsing the receipt. With no HQ charge, both seats saw the single action, click and credit price, and working card link with no empty disclosure. Checked this case at 320 × 568, 568 × 320 and 1440 × 900 in both browsers.
- Rezzed Piranhas and inspected its card link and additional cost on all 68 layouts. After removing the duplicate pool debit, repeated the checks in all 12 translations in both browsers at 390 × 844, 568 × 320 and 1440 × 900. The caption retained the 5-credit price and the receipt showed the 1 bad publicity.

Physical devices and native screen readers remain untested.

## Credit adjustments in the match log · December 15, 2026

These checks use the emulated layouts above. Physical devices and native screen readers remain untested.

- Scored Send a Message and rezzed Ansel 1.0 in multiplayer. Opened and collapsed the rez entry in the full log on all 68 layouts and the recent log on the 23 layouts where it was visible. The price went from 6 credits to 0 with one linked −6 adjustment for Send a Message. Inspected that card and hovered or tapped all three credit amounts. Escape dismissed each definition or card without collapsing the entry. WebKit at 320 × 568 and 669 × 902 timed out opening the log and passed on retry after waiting for the board to load.
- In Chromium and WebKit at 320 × 568 and 568 × 320, checked the expanded rez cost, translated table headings and source link in all 12 translations. At 390 × 844 and 1440 × 900 in both browsers, inspected both cards from the caption and opened the credit definition from the caption amount and table heading.
- Played Sure Gamble for 4 credits instead of 5 with Ghosttongue, then installed The Artist for 2 instead of 4 with Az McCaffrey and Hackerspace. Expanded and collapsed both receipts on all 68 layouts in the full log and all 23 with the recent log visible. Inspected each source, opened the credit definitions, toggled Detailed log and searched for Hackerspace. Each source showed −1 without a second debit for the total. The heap and host movements remained visible.
- After separating the movements from the price table and adjusting title wrapping, checked all 12 translations at 320 × 568 and 568 × 320 in both browsers and both logs at 1280 × 600 in Chromium. Verified the signed credit labels, source names and headings. At 320 × 568, enabled timestamps and rotated to landscape and back with each receipt open. Chromium taps at 667 × 375 in English and 568 × 320 in Japanese timed out on the first attempt and passed on retry.

## Comparing action costs and restrictions with the log · December 15, 2026

These checks use the emulated layouts above. Physical devices and native screen readers remain untested.

- On all 68 layouts, inspected Manuel Lattes de Moura and opened his shortcut menu. Played Nanomanagement to leave the Corp short of both credits and HQ cards. Gaining a credit changed the disabled tooltip from the credit shortfall to the HQ requirement. Drawing a card enabled Trash at the same price. Paid 2 credits and 2 HQ cards, opened the match log and selected Sebastião’s link beside his +1 contribution. Repeated the controls and log checks in all 12 translations at 390 × 844 in Chromium and WebKit. An engine test verified the HQ cards stayed anonymous to the Runner and spectators after restore.
- On all 68 layouts, inspected Vertigo’s rez price before and after spending the Corp’s last credits. Both menus showed Fransofia Ward and Cat’s Cradle adding 1 credit each and Vovô Ozetti subtracting 2. The disabled button retained the 1-credit price and explained the shortfall. Hover, tap and Escape left the game unchanged. Checked all 12 translations at 320 × 568 and 568 × 320 in both browsers and at 390 × 844 in Chromium. Paid 1 credit through the inspector at 390 × 844 and the shortcut at 1440 × 900 in both browsers. An engine test compared the same three adjustments to the receipt.
- On all 68 layouts, encountered Semak-samun after Tributary’s subroutine resolved with NEXT Activation Command active. Cleaver’s disabled Break button listed both sources together and required strength 7. Carmen’s explained the subtype mismatch. Hovering, tapping and dismissing the tooltips with Escape in both menus left the game unchanged. Chromium at 669 × 867 passed on retry after a timeout. Checked both explanations in all 12 translations at 390 × 844 in Chromium.
- At 320 × 568, 568 × 320 and 1440 × 900 in both browsers, linked Boomerang to Tributary. Both menus named NEXT Activation Command during the encounter with Tributary. At the next ice, both explained that Boomerang only works on the chosen ice.
- Checked HQ with Cold Site Server on all 68 layouts, both as a basic run and in Bahia Bands’ server picker. Hover, tap, Tab and Escape on the cost icon spent nothing. Enter on HQ paid 2 clicks and 1 credit for the basic run. Selecting Run in the picker prompted for the extra click and credit. Both payment entries named Cold Site Server. Archives retained its shortfall warning, Front Company’s remote remained prohibited and R&D had no extra cost icon.
- Checked all 12 translations in both browsers at 320 × 568, 568 × 320 and 1440 × 900. Rotated the open picker and back on the small phone. Chromium’s accessibility tree included the translated source and spoken units on the server title, root card and cost icon. The 1114 × 720 fold passed in all languages on retry using pane and board bounds to check the two-line price.

## Sources on card actions · December 15, 2026

- In a multiplayer match on all 68 emulated layouts, played NEXT Activation Command and inspected NAPD Cordon in HQ. Switched to the Runner, installed Boomerang and encountered Ansel 1.0. The disabled Play button and both disabled Break buttons named NEXT Activation Command in the inspector and shortcut menu. Hovering, tapping and dismissing the explanations with Escape left the game unchanged. WebKit at 820 × 1180 passed on retry after the test server failed to start.
- Across the same layouts, approached Palisade with Fransofia Ward installed. With 5 credits available, the Corp could inspect the 1-credit increase beside the 4-credit Rez button. Rezzing Nico Campaign left 3 credits. The disabled button kept the same label and cost, and its tooltip named Fransofia Ward and the 1-credit shortfall. Checked that the inspector didn’t repeat the explanation above the button.
- At 320 × 568, 568 × 320 and 1440 × 900 in both browsers, checked the inspector and shortcut menu in all 12 translations for NAPD Cordon, Boomerang and Palisade with and without enough credits. Rezzed Palisade from each surface in English and checked that the Corp spent 4 credits without a warning dialog.
- In a Corp puzzle on all 68 layouts, Manuel Lattes de Moura cost two HQ cards to trash at Threat 3. In both menus, the info icon attributed one card to Sebastião. With only one card in HQ, the disabled button kept the full price and explained the shortage. The shortcut tooltip initially covered part of a wrapped price. Repeated the checks after enlarging the icon’s tap area and verified that the tooltip cleared the button. Drew a card, used Trash from either menu and paid both HQ cards and 2 credits. Checked the price text separately in all 12 language packs.
- Checked both surfaces in Chromium’s accessibility tree in English and all 12 translations. Verified the action and source names, spoken costs and disabled states. Keyboard navigation and Escape passed on all 68 layouts for the three lockdown restrictions. Repeated the Bahia Bands keyboard walkthrough on those layouts. Checked both states of the Rez button by keyboard at 320 × 568, 568 × 320, 390 × 844 and 1440 × 900 in both browsers. Physical devices and screen readers remain untested.

## Unaffordable runs · December 15, 2026

- Stargate against Cold Site Server and Burner against Reduced Service passed all 68 emulated layouts above. The card inspector and shortcut menu retained the regular command labels. Spending a click changed Stargate’s affordable run into a warning. The warning icon stayed inside the button and clear of its text and symbols.
- Hovered, tapped and focused the warning icon. The tooltip and confirmation gave the same shortfall and cost. Opening them, pressing Escape or choosing **Cancel** left the game unchanged. Confirmed Stargate in the inspector and Burner from the shortcut menu. Both spent their normal costs without starting a run. Stargate used its once-per-turn ability and Burner went to the heap.
- Rotated phones with the confirmation open. Checked pane boundaries, safe areas and keyboard navigation. At 390 × 844 in Chromium, tapping the confirmation immediately after opening the dialog spent nothing.
- In both browsers, checked both cards in all 12 translations at 320 × 568, 568 × 320 and 1440 × 900. At 390 × 844, 568 × 320 and 1440 × 900, a move submitted directly to the server closed the stale confirmation. Opening it again showed the new shortfall. Physical devices and screen readers remain untested.

### Choosing a server after paying

- Played Bahia Bands on all 68 emulated layouts. Before payment, only R&D and Archives were available as shortcuts. After payment, the board also showed a one-click shortfall at HQ from Cold Site Server and a disabled Run button on Server 1 from Front Company. Checked both tooltips by hover or tap, Escape, and rotation with the HQ confirmation open. Canceling left the server decision open. Choosing HQ anyway ended the event without starting a run or charging the toll. Restarted and chose R&D to run normally. Reran 390 × 844 in Chromium after correcting the screenshot bounds.
- On the same layouts, checked Light the Fire!, Finality and Eru Ayase-Pessoa against Cold Site Server with and without enough clicks. None offered a shortcut to the server. With a one-click shortfall, canceled each in the card shortcut menu and confirmed it in the inspector. Checked the event cost, self-trash, core damage, tag and once-per-turn use where applicable.
- Checked the server controls, both explanations, the run reminder and **Choose anyway** in all 12 translations at 320 × 568, 568 × 320 and 1440 × 900 in both browsers. Inspected Server 1 without making a choice. At 1440 × 900, checked the Chromium accessibility tree in English and all 12 translations for the disabled run, site inspection, both tooltips, the warning on the Cold Site Server card and HQ, the confirmation and the spoken click cost. Physical devices and screen readers remain untested.
- On all 68 layouts, moved keyboard focus through the servers using Tab in Chromium and Option-Tab in WebKit. Both explanations stayed visible when focus scrolled their buttons into view. At 568 × 320, scrolling the board again dismissed the HQ warning. The server choice and resources stayed unchanged.

### Naming the cards that affect a run

- Repeated the Bahia Bands, Light the Fire!, Finality and Eru Ayase-Pessoa walkthroughs across all 68 emulated layouts. The prohibited server named Front Company. The shortfall tooltips, confirmations and notices after choosing to proceed named Cold Site Server. Canceling left the decision and resources unchanged. Chromium at 382 × 618 passed on retry after the browser timed out.
- At 320 × 568, 568 × 320 and 1440 × 900 in both browsers, compared the source names in the picker and all three pre-payment warnings with the localized titles on the board. Checked all 12 translations.
- At 390 × 844 and 1440 × 900 in Chromium, put both Cold Site Server and Reduced Service in HQ. A click shortfall named only Cold Site Server. A shortfall in clicks and credits named both cards once. The payable toll named both.
- Keyboard navigation passed all 68 layouts. Both tooltips showed a bold source name above the explanation. At 1440 × 900 in Chromium, checked the accessibility tree in English and all 12 translations. The server name, card, warning icon and **Choose anyway** described the source and shortfall with the spoken click unit. Physical devices and screen readers remain untested.

## Unavailable card actions · December 15, 2026

- Both the puzzle and multiplayer walkthroughs passed the 68 emulated layouts above in Chromium and WebKit, including all ten iPhone Duo sizes, short landscape phones, hinges, safe areas and mixed inputs. Reran interrupted Chromium cases in a fresh browser, including two hosted-card timeouts.
- In isolated puzzle matches, inspected Petty Cash in HQ and Archives with 2 spendable credits. Gained a credit and checked that the explanation changed to the first-action requirement. Checked Synapse Global with no tags, Sure Gamble hosted on Bling, and both abilities of The Artist. Hovered or tapped the disabled buttons, dismissed the tooltips and played the available ability. Checked the hand preview, pile hints, button labels and costs, rotation with details open, and reachability of controls and tooltips.
- In multiplayer, inspected another card and opened its full details while resolving Predictive Planogram. Checked the restriction in the floating reader, the unchanged choices on return and the other seat’s view.
- The card shortcut menu passed all 68 layouts. Right-clicked and pressed Shift+F10 to inspect Petty Cash in HQ and Archives and both abilities on The Artist. Checked hover, tap, keyboard navigation, Escape, returning to the pile and using the available ability. A second right-click opened the inspector on desktop. Checked the Archives cost in all 12 translations at 320 × 568, 568 × 320 and 1440 × 900 in both browsers. On those three sizes, used **Install…** as the Corp and checked the disabled shortcut during the Runner’s turn.
- Compared available and unavailable copies of Petty Cash in HQ and Archives and the install ability of The Artist in Chromium at 390 × 844 and 1440 × 900. All 12 pairs showed the same effect, cost and detail in the inspector and shortcut menu.
- Repeated all three walkthroughs with the board’s standard tooltip placement and styling. Each passed all 68 layouts. Four Chromium safe-area cases passed in a fresh browser after the test browser closed. Tooltips stayed in the same display pane as their buttons. Opening an explanation preserved the layout and scroll position. It can cover nearby text until dismissed.
- Checked the cost and identity restriction tooltips in all 12 translations at 320 × 568 and 568 × 320 in both browsers. Physical devices and screen readers were not tested.

### Printed ability order and costs

- Repeated the puzzle and multiplayer walkthroughs on all 68 layouts. The disabled identity button named Synapse Global in its accessible label. With no install target, The Artist kept both ability rows and the same compact inspector layout. Two Chromium puzzle cases passed on retry after a hosted-card timeout and a size change while Archives details were loading.
- Repeated the shortcut menu walkthrough on all 68 layouts. Started with both abilities of The Artist available and used the first. Its disabled button kept its place and accessible label in the shortcut menu and inspector. Used the second ability from the inspector. Rechecked the translated cost and identity restrictions at 320 × 568 and 568 × 320 and the shortcut menu cost at both sizes and 1440 × 900. All 12 translations passed in Chromium and WebKit.
- Encountered Palisade with Cleaver in a multiplayer match on all 68 layouts. The shortcut menu explained the strength requirement and showed a separate price for each activation. Raised strength and broke the subroutine. Checked identical accessible labels and cost placement before and after the break became available, and verified both payments.
- On all 68 layouts, inspected Petty Cash during a paid ability window, opened **Plan next action** and canceled. The explanation switched from action timing to the credit shortfall and back. The original decision was unchanged. Two WebKit portrait cases passed after retrying page load timeouts. All five walkthroughs used emulated devices and inputs. Physical devices and screen readers were not tested.

### Inspector and shortcut menu parity

Each walkthrough below passed all 68 emulated Chromium and WebKit layouts. Physical devices and screen readers were not tested.

- Checked the separate cost and accessible label for Cleaver’s manual break in the inspector and shortcut menu, both before and after raising strength against Palisade. The inspector kept the pump and break prices visible alongside **Break all**. Broke the subroutine manually and checked both payments.
- Spent the last credit to advance Offworld Office, then scored it. In both menus, Advance stayed above Score as their availability reversed. Hovered or tapped each disabled button and verified the requirement, then used the other action.
- Approached Ping with the Runner holding priority. The Corp’s disabled Rez button showed the 2-credit price and explained the priority requirement. After the Runner passed, checked the same accessible label in the shortcut menu and paid 2 credits to rez.
- Opened Penrose in both menus. Compared its strength and subtype restrictions, paid for a stealth boost, then spent 1 credit to break with its barrier interface. The boost, barrier and code gate controls kept their order and accessible labels. Checked keyboard access and subtype labels in English and all 12 translations at 320 × 568, 568 × 320 and 1440 × 900 in both browsers.
- Used The Artist’s income ability from the shortcut menu. Checked that it kept the first row and accessible label when disabled, then used the install ability from the inspector.
- Reviewed the run warnings on Stargate and Conduit, activated the abilities from the shortcut menu and inspector and continued without running. Hovered or tapped Cataloguer’s disabled button to see its power counter requirement.

## Expired games in Match history · December 15, 2026

- Signed-in and guest walkthroughs each passed the 68 emulated Chromium and WebKit layouts above, including all ten iPhone Duo windows, short landscape phones, hinges, safe areas and both mixed inputs. Let a lesson expire with **In progress** open. Checked the counts, all four filters, the last score and expiry time, and that expired entries offered no resume or recording controls. Searched, rotated, reloaded, cleared an empty search and resumed a different game.
- Checked both pages of a signed-in player's 32 expired games with Back and Forward. Found a multiplayer opponent, Heist, campaign and puzzle attempts after cleanup. Exercised the filter and dates in all 12 translations at 320 × 568, 568 × 320 and 951 × 585 in both engines. Physical devices and screen readers were not tested.
- Rechecked shared game names in **Close games** in all 68 layouts. The first local setup had the public quota disabled and a second fixture couldn't serve a linked public folder. With the 16-game quota enabled in the disposable server and a local copy of the build, verified the default selections, puzzle name and checkbox, rotation, clearing and canceling.
- All 139 focused server tests passed, including search across the expiry deadline, private recording cleanup, both multiplayer seats, guest deletion, puzzle totals and Heist progression. The build, release history, language checks and all 54 puzzle checks passed.

## Heist expiry · December 15, 2026

- Both walkthroughs passed all 68 emulated layouts above (136 cases). Chromium covered 39 configurations and WebKit covered 29, including the ten iPhone Duo sizes and short landscape phones. The Chromium runs included folds, safe areas and mixed inputs. Physical devices were not tested.
- Completed a Warehouse raid, started Lab and let the 30-day deadline pass in a disposable database. The open slot freed immediately, the earlier win stayed in Match history and the expired raid gave no reward or loss. Tested a stale move and attempts to continue the old job before and after cleanup. A fresh attempt started with a new deal. Separately, a completed preparation could still advance after its replay expired.
- Opening the previous result used to put that raid first in the browser cache and show a stale continuation action. After the fix, the latest deal determined which attempt was current. Tested signed-in and guest expiry from Home, the deadline and Resume in Match history, rotation, reloading, cleanup and starting over from the Safehouse.

## Open matches and concessions · December 15, 2026

- All seven walkthroughs passed the 68 emulated layouts above (476 cases), including all ten iPhone Duo sizes, short landscape phones, both hinge orientations, safe areas and mixed inputs. Checked touch, pointer, keyboard, focus, rotation, scrolling and return paths. Physical phones and foldables were not tested.
- Used disposable PostgreSQL schemas. Tested the public quotas against the server and enabled the same admission check in an isolated browser fixture. Checked the exact 7-day and 30-day boundaries, guest claims, old saves, room cleanup, replay retention and a solved puzzle reopened before expiry. A slot freed at the deadline, before cleanup ran. Conceding could not bypass the separate 2,000-recording limit.
- Tried to start a Skirmish, lesson, campaign chapter, puzzle and Heist at the limit. Tested room readiness for a full player and a full opponent, rematch, rewind, shared puzzles, old links and guest games expiring in an open tab. Followed the Match history and Puzzles shortcuts and retried after a slot opened.
- Opened **Close games** with 14 solo games and two multiplayer games. Only the solo games started checked. Tested clearing, changing and cancelling the selection, reviewing the loss and Heist warnings, going back and confirming. An opponent moved during review. The other 13 selected games closed and the changed table needed another confirmation. Confirmed an off-turn concession from the board during a rewind proposal and verified the result on both seats.
- Tested an empty list and a guest choosing just one game. Interrupted one list response, retried and cancelled. All 16 games stayed open. Reproduced WebKit retaining the background Skirmish grid on rotation at 594 × 368 and 568 × 320. Verified the dialog stayed in bounds and the setup page reflowed on dismissal.

## Rewind history requests · December 15, 2026

- Before the fix, an instant rewind from the picker sent another history request while the dialog closed. Reproduced this in solo and room games in Chromium at 568 × 320 and 1280 × 720.
- Checked all 68 emulated layouts above in Chromium and WebKit, including every iPhone Duo size, short landscape phones, folds, safe areas and mixed inputs. Tested signed-in and guest solo games and a two-player room. A new move refreshed the open picker and cleared the selection. An instant rewind closed it without requesting history again. Reopening it fetched the current decisions. Also checked dismissal, a rewind in another tab and an accepted room proposal.
- Used taps, clicks and keyboard input. Checked reachability, focus after closing and rotation with the picker open. In WebKit at 951 × 585 and 951 × 620, rotating back to landscape sometimes left the list at its taller height until the first tap. That tap missed the last row. Both sizes passed on retry, through **My last decision** and with a selection made before rotation. Physical devices were not tested.
- The build, 18 server tests, all 54 official puzzles, language checks and release history passed. Ran the game checks in an isolated copy with repository line endings. Verified the restarted server on port 4310 against the built files.

## Puzzle results with a dialog open · December 15, 2026

- Reproduced repeated rejected moves after the AI or another tab finished a puzzle while Timing or Concede was open. The old controls stayed clickable and the server replied “The match is over.” The saved result was unchanged.
- Both walkthroughs passed all 68 emulated layouts above, including every iPhone Duo size, short landscape phones, folds, safe areas and mixed inputs. Opened each dialog before the last move and checked that the result dismissed it without sending another move. Tested Step back after a win and a loss, and Restart after stepping back. The second-tab walkthrough covered signed-in players and guests. No unexpected requests or browser errors occurred in the passing runs.
- Used taps, clicks and keyboard activation, checked reachability and rotated ordinary mobile layouts with each dialog open. The Timing icon extends beyond its button’s inner width on small screens, so the second-tab walkthrough checked the button’s bounds and actual tap target. WebKit at 669 × 902 needed a longer test-only AI delay to finish rotation before the last move. Physical devices were not tested.
- Verified 67 server tests, including rollback and trace privacy for stale and finished boards, all 54 official puzzles, the build, translations and release history. Used repository line endings in an isolated copy for the game checks. Verified the restarted server on port 4310 against the build.

## Match logs in puzzle recordings · December 14, 2026

- Reproduced a rejected match log request after seeking in a draft. Retry repeated the same request. On a long recording, checked that all 37 captions returned, including the 19 preceding the recent window. No draft requested a saved match log after the fix.
- Both walkthroughs passed all 68 emulated Chromium and WebKit configurations above, including short landscape phones, every iPhone Duo viewport, folds, safe areas and mixed inputs. Resumed a recording, stepped back and forward, selected an earlier move, finished the line and edited an opponent reply. Opened the log, searched, rotated and returned, dismissed it and reopened it. Checked touch, keyboard, mouse, focus return and control reachability. With a simulated older server response, the log identified recent events without offering Retry.
- Repeated the matrix after waiting for account startup before navigating. Some earlier WebKit runs had interrupted that request. Physical devices were not tested.
- All 146 targeted tests, all 54 official puzzles, the build, release history and language checks passed. Ran `npm run check` in an isolated copy with repository line endings after the Windows checkout's CRLF conversion failed the saved-position text comparison. Verified the restarted server on port 4310 against the built files.

## HQ flips, decision panels and counter feedback · December 14, 2026

Walked through live games and replays across the 68 emulated Chromium and WebKit configurations above. Used real inputs and confirmed actions, with controlled animation times for the frame comparisons.

- **HQ access** · On `46003d01`, left two cards in live play in every layout and checked all eight sleeves in 16 additional five-card hands. All 336 turns switched stacking at the midpoint. At 1280 × 720 the center moved 40.07px between samples at 49.99% and 50.01% on the old build and 0.014px on the new build. Across both directions the largest movement was 0.019px. Resting positions matched within 0.36px. All 84 shuffles completed. In Runner replays, 134 mid-pulse returns began within 0.03px. Both titles were offscreen in one short landscape layout.
- **Early decisions** · Stepped forward to steal and pay to trash at 28% and 68% of the reveal on `2eca234d`. Repeated the timing-sensitive cases on the local build `56e38c30`, holding all surfaces on the same frame. Across 272 comparisons the outgoing card kept the correct printing and matched the visible center and dimensions within 0.27px. On the local build, also checked rapid double Leave, seeking, switching seats, reduced motion, and the fan turned off at 568 × 320, 669 × 902 and 1280 × 720 in both browsers. Mid-turn continuations and reversals matched exactly. All 24 visible mid-pulse steals and trashes matched within 0.11px.
- **Decisions and ice** · On `4e37e047`, rotated into each layout, including changing fold direction. All 272 quick inspection changes resumed at the current panel height and top. Pressed Back during a slide in all 68 layouts. In replays, broke ice during rez and rewound in every layout. The back stayed hidden after the turn, overlays cleared and the replay desk kept its dimensions. Also recorded advancing during bypass and breaking during rez at 1280 × 720.
- **Counters** · On `154ea658`, paid for 204 advances in live games. All 124 visible badge replacements matched the prior translation within 0.06px and scale within 0.001. Twelve final badges were offscreen as the discard prompt opened. Input preserved the trail and badge in all 68 layouts. Reduced motion cleared them. Rewound and resumed in both browsers at 382 × 580, 568 × 320 and 1280 × 720. Recorded repeated advances and drawing straight into an install in live games at 1440 × 900.

The counter walkthrough exercised advancement. Other counter types and physical devices were not individually tested.

## In-game chat timestamps · December 14, 2026

The 68 emulated layouts above passed across Chromium and WebKit, including 11 docked chats and 57 dialogs. Three Chromium layouts (382×580, 594×368 and 385×609) passed on retry after waiting for the popover to settle before checking its bounds. No physical devices or screen readers were tested.

- Opened chat from an incoming preview. Checked hover, tap, keyboard focus, dismissal, unread navigation, repeated messages, drafts across rotation and the saved clock after reload. Escape dismissed the tooltip without closing chat. A new message left keyboard focus and the reading position on an older message.
- Checked all 13 languages with long names, both clock formats, the date, seconds, time zone and the one-hour cutoff for relative time. All 312 localized tooltip samples passed after fonts loaded. One early WebKit sample closed during initial layout. Checked translated settings from 320 to 1,280 pixels, including 480 and 481 pixels.
- Verified original spectator message times from the waiting room and live match with log timestamps off. Neither message appeared in the replay. Rechecked Match log diamonds and repeated actions in live play and replay on 320×568 and 1366×768 in both browsers and on both mixed inputs.

## Runner shortcuts in recorded opponent replies · December 14, 2026

Both walkthroughs passed in Chromium and WebKit across the 68 emulated configurations above on browser build `713a5cdc`. This included the ten iPhone Duo windows, short landscape phones, hinge and safe-area overrides, and both mixed inputs.

- **Runs and hosts** · Canceled a drag, installed on the second of two facedown ice and on a rig host with a discount, then changed the run destination from R&D to HQ before confirming. Rotated with the reply open, checked one saved reply per gesture and inspected each after reload. The replay preserved the destination, host positions and credits. The hidden ice reference contained no card name. Mixed inputs also passed hover, hand lift and touch drag.
- **Grip payments** · Selected subroutines 1 and 3, rotated after choosing one payment and selected the second copy of a duplicate. Checked the card names, ice, rows and counter cost in the confirmation, the saved grip slots and the broken rows after reload. Recorded a strength boost alone with the remaining card. Nine Chromium cases passed after spacing out taps and two after waiting for autosave.

On the final browser build `7dba2c8f`, repeated runs and hosts at 568 × 320 in both browsers and both 1440 × 900 mixed inputs. Repeated grip payments at 594 × 368 and 1280 × 600 in both browsers. Chromium used touch drags on touch layouts. WebKit used taps and mouse drags. Physical devices and screen readers were not tested.

The [rules audit](tests/audit/puzzleParity.ts) checks offered targets and grip payments through serialization. The [server checks](tests/server/puzzleShortcuts.test.ts) cover interrupted payments, stale selections, private publication, the live opponent and solution playback. All 3,026 tests passed before moving the shared code. On the final code, one unrelated guest-account test hit a broken pipe and passed on retry with all 20 other tests in the focused run. All 54 official puzzles, the build, packaging, release history and 12 language packs passed.

## Puzzle recordings and opponent replies · December 14, 2026

Used signed-in authors and guest solvers on disposable servers. The recording walkthroughs used Chromium and WebKit across the 68 emulated layouts above, including all ten ordinary iPhone Duo sizes, short landscape phones, folds, safe areas and both mixed inputs.

- **Failed and unfinished lines** · Recorded a rez, toggled **Opponent replies only**, kept a reply after a missed goal, and checked the guidance for a loss without a recorded reply. Verified that publication stayed blocked until a winning line was added. Branched, removed a line, compared moves, edited a competing reply, rotated, downloaded JSON, reloaded the draft and published a private link. A guest watched the winning line and returned to the puzzle. All 68 layouts passed. Chromium at 669 × 902 and WebKit at 1920 × 1080 timed out loading a page and passed separately. Checked the labels, help, status and tie priority in all 12 translations at 320 × 568 and 568 × 320 in both engines.
- **Repeated triggers** · Chose each of Ob’s triggers after trashing rezzed ice with Mutually Assured Destruction. Checked the card names and the replacement offered for each choice. Also recorded the multi-card trash from the opponent’s board. All 68 layouts passed, including Simplified Chinese at 1280 × 600 in both browsers.
- **Ability order** · As both solver and opponent, ordered two turn-start abilities, canceled the queue during a draw prompt and checked the saved moves. Dismissed and reopened the order editor, rotated, stepped back and forward, reloaded and answered the prompt. All 68 layouts passed.
- **Program installs** · From the Runner opponent’s board, opened **Install & trash programs…**, recorded the review and selected two optional trashes. Rotated before confirming and checked both saved rig slots, including the second copy of a duplicate. All 68 layouts passed on browser build `71ae1b57`.
- **Opponent selections** · Ended a turn with selected discards, replaced the outer of two identical ice during a Corp install and broke only the second subroutine as Runner. Checked captions, rotation, autosave, reload and editing. All 68 layouts passed. After correcting the ice install price, checked the 1₡ quote before and after reload on eight layouts including both engines, safe insets, a hinge and both mixed inputs. The seven discard tiles were reachable after scrolling at 667 × 320 with safe insets.

The [recorder checks](tests/audit/puzzleParity.ts) run during the rules suite. They check that every acting-seat choice has a unique portable move, replay choices with identical descriptions and compare accepted board selections with their saved and restored plans. A counted run over 1,336 engine and ruling tests checked 38,780 choices, including repeated offers. Of those, 45 needed an extra reference. All 54 official puzzles verified. An unrelated account test server failed to boot on the first full run. All 3,020 tests passed on the rerun.

Physical devices and screen readers were not tested.

## Continuing interrupted board animations · December 14, 2026

Exercised the board in Chromium and WebKit across the 68 emulated configurations above, including all iPhone Duo sizes, short landscape phones, hinges, safe areas and mixed inputs. Compared the moving card with the first frame of the next effect.

- **Leaving cards in HQ** · In live double access on `55a72ca7`, left two copies of the same title, including a repeated temporary handle. All 94 visible returns matched the card's pose and opacity. Across 2,143 frames the foreground and underlying art stayed within 0.04px. In 21 layouts the titles were offscreen. All 68 finished and shuffled without lingering previews. Eight rapid finishes during the next flip also passed.
- **Replay controls** · Stepped through both accesses in Runner and Both sides views on all layouts. Checked the peak on `55a72ca7`, then the lift and return on `69f40cb5`. The latter also scales the returning art to the newly available space at 669 × 867 and 669 × 902. The 265 mid-pulse returns in that pass matched within 0.22px at launch and the surfaces stayed within 1px. The titles were offscreen at 667 × 320 with safe areas. Repeated three late presses at the peak. Checked manual tap and keyboard input, rapid turns, seeking and changing seats. All 24 visible steals and paid trashes in a three-size regression check matched within 0.11px. Disabled fans and reduced motion passed at 382 × 580, 568 × 320, 669 × 902 and 1280 × 720 in both browsers.
- **Other hand movements** · On `07f08e12`, drew and immediately installed the same card in all 68 layouts. Caught 48 while still moving, within 0.26px of the draw's center. Checked damage and sabotage from both seats, including the fan-off fallback, at 568 × 320 and 1280 × 720. Repeated the draw after refactoring and exercised mulligans, searches into installs, played cards landing, hosting and deck shuffles on `a1cbb127`. On `69f40cb5`, repeated four immediate installs and interrupted 29 confirmed discards, including all ten Duo sizes in both browsers. Discards finished without changing which copy left or exposing controls on the moving card.
- **Rapid installs and runs** · Advanced real replays with controlled timing and simulated presses on all 68 layouts. Across 1,224 rapid installs, surviving cards and server titles stayed within 1.4px per axis. Both seats passed 136 breaks during rez, 272 presses during bypass or redirect and 136 advances during bypass. The run marker's largest jump on advance fell from 91px to 0.22px.

On the local game build `2d63b34b`, repeated Runner and Both sides double access at 1280 × 720 and 669 × 902 in both browsers. All 16 returns matched within 0.03px at launch.

Panel resizing and counter feedback received code review. The walkthroughs do not cover every pair of effects or every point in a 3D turn. Physical devices and screen readers were not tested. See the [board animation guide](ui/table/MOTION.md) for the interruption and cleanup rules.

## Stealing or trashing during the HQ pulse · December 14, 2026

At 1280 × 720 on `7dba2c8f`, a paid trash in live play jumped about 6px back into HQ. Stepping forward in a Both sides replay could shift the card about 15px and change its size before it left. On `6c2852dc`, compared the card at confirmation to the first frame of the score or trash animation. Both retained the visible position, size and tilt.

- **Live play** · Exercised Steal and paid Trash with Always and Off on all 68 layouts. Checked Auto during lift and return at 1280 × 720, 1920 × 1080 and 568 × 320 in both browsers. Repeated six late decisions. Across 76 steals and 55 trashes mid-pulse the card stayed visible, starting within half a pixel of the moving face. Scrolling took 21 titles out of view. Those accesses, eight collapsed fans and all 136 actions with the fan off used the usual fallback. Canceled four presses and confirmed that the pulse finished without submitting. Eight reduced-motion decisions resolved without flights.
- **Replays** · Used Next move and the right arrow key in Runner and Both sides views on all 68 layouts. All 270 visible departures matched within 0.35px, with no blank frame. Two accesses scrolled out of view. Those and all 136 actions with the fan off used the usual fallback. Repeated both actions during the lift and return in both views at 568 × 320 and 1280 × 720. Checked Auto and reduced motion on six layouts and rewind and perspective changes on ten. No card, badge or private handle lingered after the move.

Used Chromium and WebKit emulation, including short landscape phones, all ten iPhone Duo sizes, safe areas, hinges, folds and mixed inputs. Physical devices and screen readers were not tested.

## Settling behind servers after HQ access · December 14, 2026

Compared the same access at 1280 × 720 in WebKit on `71ae1b57` and `6c3b5bfc`, stepping through 60 intervals from the peak of the pulse to cleanup. On the earlier build the overlap changed most on the last frame. On the new build the server header returned gradually and the card stayed opaque in the gap beside it. The last frame and the resting card looked the same. Recorded two consecutive live accesses and the closing shuffle at normal speed in Chromium.

- **Live play** · Checked Auto, Always and Off through double and full HQ access on all 68 emulated layouts. In 4,058 return frames across 386 pulses, the foreground lost opacity smoothly and the card stayed opaque. Scrolling took 44 titles out of view and skipped those lifts. All 860 flips, 172 shuffles, previews and 136 server inspections passed. Hand, rig, ice and server sizes and scroll ranges matched the earlier build. The last 53 layouts used an isolated server from `4ad9ef2b` while unrelated server edits were underway.
- **Replays** · Across 68 layouts, all 952 comparisons preserved board geometry and visibility. Sampled all 167 visible returns, repeating fast playbacks at normal speed where needed. The foreground and the opaque card stayed within 0.18px. One title scrolled out of view at 667 × 320 with safe insets and correctly skipped the lift. Checked reduced motion, Off, both perspectives and 48 rotations. Seeking or switching seats mid-pulse cleared the effect and restored the correct card faces or backs.
- **Agendas and early choices** · At 390 × 844, 568 × 320, 1280 × 720 and 1920 × 1080 in both engines, the card and point badge stayed aligned within 0.03px through the lift and return. All 16 steals and paid trashes during the return took effect immediately. Early input still ends the pulse and starts the next move from the resting slot. Checked Leave during both pulses at 1280 × 720 and 1440 × 900, including mixed input. All sleeves returned without lingering glow or exposed faces.

WebKit holds used simulated pointer events. Physical devices and screen readers were not tested.

## Full-size HQ reveals behind servers · December 14, 2026

Compared `6e9f6b63` to `b94731be` on all 68 emulated layouts above. The follow-up build `7af12ade` kept agenda points clear of the next revealed card and prevented an offscreen pulse from covering player stats.

- **Live play** · Checked two accesses and a full three-card breach with Always, Auto and Off. All 774 revealed faces matched their backs. Compared hand, rig, ice and server dimensions and scroll ranges. Auto matched Off. All 946 sampled overlaps reached the server controls. Checked horizontal scrolling from the labels in 14 Chromium touch layouts and 12 WebKit windows with a wheel at matching sizes. Mobile WebKit automation lacks wheel input.
- **Replays** · All 952 comparisons preserved neighboring components, scroll ranges and full-information views. Checked 456 faces with normal and reduced motion. At 58 overlaps, clicking or tapping opened the intended server. Checked preview, inspection, rotation, rewind and both orientations. Repeated Runner access on the final build in all 68 layouts. The 84 visible double accesses each mixed once. The 52 collapsed views skipped the fan effects. Of 168 reveals, 167 pulsed at sleeve size. In the 667 × 320 replay with safe insets and Always, the first title had scrolled out of view. The flip stayed in the mat and the signal came from HQ. The next card pulsed normally.
- **Early decisions** · Selected Leave during both pulses at 1280 × 720 and 1440 × 900 in both engines and with both mixed inputs. All five backs returned with no stale artwork or glow.
- **Scrolling** · Rechecked 21 live layouts on the final build. All 105 accesses opened the right panel. Of those, 71 pulsed and 34 skipped the lift with the title above the board. On 375 × 667 and 390 × 844, tapping the exposed part of Archives opened the right server in both browsers.
- **Steals and paid trashes** · Checked 544 departures in live games and Runner replays on the final build. All 272 visible faces matched their backs and started moving within a pixel of the original position and size. All 136 agenda badges cleared the next card and stayed at least 5.5px above the servers. All 356 sampled overlaps reached the server headers. The 272 departures with Off started at HQ.

Retried two database connection failures and two Chromium timeouts at lower concurrency. Repeated three missed WebKit pulse samples and waited for the art to decode at 320 × 568. All passed. WebKit holds used simulated pointer events. Physical devices and screen readers were not tested.

## Whole cards during HQ access · December 14, 2026

Checked browser build `b94731be` across all 68 emulated layouts above, including short landscape phones, every iPhone Duo size, folds, safe areas and both mixed inputs.

- **Live play** · Accessed two cards and then all three in HQ with Auto, Always and Off. All 774 face measurements fit inside the fan with the title, middle and bottom edge reachable when scrolled into view. Checked inspection, desktop hover, rotation, 860 flips and 172 closing mixes. Auto and Off matched for ice, servers, rig, near hand and scroll ranges. On an open 1440 × 900 board the face stayed at 85 × 119px. With ice at 1280 × 720 it settled at 47 × 66px. Picked Leave during both pulses in Chromium and WebKit at those two sizes and with both mixed inputs. The next access appeared immediately and all five backs returned after the second decision.
- **Replays** · Compared 952 views against `bb03a51b`. Neighboring components, scroll ranges, Corp views and both full-information orientations matched. Checked 456 faces with normal and reduced motion. All 84 visible double accesses flipped each card and mixed once on closing. The 52 collapsed views skipped both effects. Checked inspection and rewind on all layouts and rotation with inspection open on 48.
- **Steals and paid trashes** · Followed 544 departures in live games and Runner replays with Always and Off. Checked agenda badges and the first frame after the choice. Visible cards started within 0.30px of their original center and 0.72px of their original size. With Off they started at HQ. A Chromium replay at 667 × 375 timed out and passed on retry.

On tight boards the full-size pulse can briefly cross a server label. It leaves the control clickable and clears the label as it settles. With Always, 19 first accesses in live games and one in the 667 × 320 replay with safe insets skipped the pulse. In each case scrolling toward HQ moved the card center above the visible board. Scrolling back shows the whole card. Auto hides the fan there. Physical devices and screen readers were not tested.

## Extra room for hidden hands · December 14, 2026

Compared browser build `930121e8` with `93008d08` and `bb03a51b` across all 68 emulated layouts above. The final build restored clipping for hidden HQ and applied the same boundary to Grip. Repeated all live Auto comparisons and all WebKit checks on that build.

- **Live games** · Compared both seats at the opening, after installing ice and after filling the rig. Across 408 comparisons, the backs, lower hand, servers, ice, rig and panels kept their sizes. Row positions and scroll ranges matched. Repeated the final board with Off. At 1440 × 900, the visible HQ strip grew from 79 to 105px before the first install and from 79 to 85px afterward. At 1280 × 720 with ice it stayed at 62px. Inspected the hidden hands and followed the backs as the gaps closed. Rotating a 390 × 844 phone to landscape hid the fan and rotating back restored it.
- **Access** · Drew from R&D and accessed two, then all three cards in HQ with Auto, Always and Off. All 860 flips kept the card dimensions. Each of the 172 mixes followed the final decision. Checked the access panel and inspection controls. Auto matched Off for lower hand, rig and ice sizing and scrolling.
- **Replays** · Compared 952 views across both seats with private and full information. The revealed fans kept their size. All 84 visible double accesses flipped twice and mixed once. The 52 collapsed cases skipped both effects. Checked 56 clicks and taps along the lower edge in the 14 layouts that showed more of the backs, including tablet rotation with details open.

The first WebKit pass with Always counted the clipped part of HQ as up to 49px of extra scrolling. The final pass restored the original HQ scroll range and removed 11–30px of unnecessary scrolling in 22 WebKit Grip replays. At 820 × 1180 and 1920 × 1080, Chromium reported 3px and 6px of extra lower-hand scrolling during the opening animation. Both matched the original measurements after settling. Repeated a timed-out WebKit load and a mixed-input inspection with separate taps. Physical devices and screen readers were not tested.

## Hand pickups and hidden backs · December 14, 2026

Ran the 68 Chromium and WebKit layouts above, including every iPhone Duo size, short landscape phones, safe areas, both fold directions and both mixed inputs. The sweeps spanned browser builds `f2f4a6f5`, `706c6db8`, `5ce72be1` and `930121e8`. Repeated affected cases after corrections to settling, scrolling and offscreen destinations. Checked the centered artwork separately on the last build.

- **Plays and installs** · Checked seven actions from both seats with Always and Off. All 952 own-hand launches reused the previous image. The 476 launches from visible hidden fans matched a painted back within 1 CSS pixel. Facedown Corp installs stayed private. Checked ice, hosted cards, simultaneous effects, compact titles and destinations outside the scrollport. On both engines at 568 × 320 and 1280 × 720, all 56 revealed replay launches reused the matching image.
- **Draw and access** · Redrew both opening hands and drew from R&D in live games. A hidden draw landed opaque at the receiving back’s center, width and angle in all 68 layouts. With Off, the flight used HQ. During two accesses, both reveals remained visible through the second decision. Only after finishing did the faces turn back and the three backs mix. Checked direct plays to the score area from both replay seats in all 68 layouts.
- **Auto** · Repeated the draws and double access on the final build in both engines. At 568 × 320 and 812 × 320 the fan stayed hidden. At 390 × 844 the prompt hid the fan during both accesses. Three plain backs returned afterward with no flip or mix. At 1280 × 720 and 1440 × 900 both flips and the closing mix played in the visible fan.
- **Discard, shuffle and returns** · Verified 340 opaque hidden pickups, including pairs for discards and shuffles. The fan closed the corresponding gaps. Checked exposed ice returning to HQ and a reveal leading into a changing hand layout. Where the hand was unavailable, the flight used the pile. Checked that no hidden face or hand handle accompanied a back.
- **Trash and damage** · Checked the paid trash of an accessed HQ card, a grip payment, sabotage and net damage in both live seats and replay with Always and Off. All 1,632 views passed after targeted retries. The HQ cut matched the full image under the cropped access strip. The public grip payment turned over before the cut. Hidden losses covered all six possible pairs in a four-card fan. A stationary pair needed no glide when both outer cards left.
- **Card backs** · On Chromium at 1440 × 900, paired different designs across the two seats until each seat had used all eight. Checked the centered mark and background, 24 Corp ice installs, eight Runner installs and 16 HQ flips. Recorded both seats with and without the fan. The crop can hide part of the centered logo. No artwork variant is needed.

Several checks timed out under concurrent browser load or during a build change. Those cases passed after isolated reruns. A WebKit viewport change and a portrait access prompt each detached the hand before the test could scroll to it. Repeated those checks after letting the layout settle and checking whether the fan was visible. These checks used emulation. Physical devices and screen readers were not tested.

## Sabotage, damage and guided play · December 14, 2026

Exercised each change across the 68 emulated layouts above, including short landscape phones, every iPhone Duo size, hinges, folds, safe areas and both mixed inputs. The main walkthroughs preceded a correction for the +N tile in large hidden hands. Repeated the affected case on the final build.

- Checked two HQ cards and two R&D cards going to Archives in both live seats, Runner and Both sides replays, and with the opponent’s hand off. Verified the footage against the departing slots, including angle, size, full opacity, clipping, closing sleeves, pile counts and cleanup on rewind or reduced motion. Hidden sleeves carried no card handles or faces. At 320 × 568 in both engines, seven cards shown as five backs and +2 became five backs. One cut started on the vacated sleeve and the other represented a card from the overflow. Turning motion back on immediately before confirming also worked at 568 × 320, 390 × 844 and 1440 × 900.
- Checked two net damage in 272 live and replay views. The 544 outgoing cards stayed opaque while the board settled. Their centers shifted at most 0.34px when the cut took over. Verified both halves, the Heap destination and total, repeated steps, interrupted playback and reduced motion. Repeated the desktop, portrait and short landscape cases in both engines on the final build.
- Played the changed decisions in four lessons and opened the four relevant Field guide topics. Checked early peeking, hand counts, HQ access, leaving an asset, stealing an agenda, points, tags, the shrinking grip and both Tithe choices that deal damage. Checked rotation with card details open and localized search. The walkthroughs covered English and all 12 translations in both engines. In a second pass through Tithe, the original image remained in the cut in all 22 views where the lost card was onscreen. All 68 showed the right card in the Heap.

At 932 × 430 in WebKit, the lower hand was still moving when first measured. It centered within 0.01px on a settled repeat. Seven Chromium lesson checks hit the double-click guard and passed with separate taps. These checks used emulation. Physical devices and screen readers were not tested.

## Cards leaving a hand · December 14, 2026

Checked HQ flips, steals, sabotage, damage and both opening redraws across all 68 emulated Chromium and WebKit layouts, including short landscape phones, all iPhone Duo sizes, folds, hinges, safe areas and mixed inputs. The sweeps spanned successive builds. Repeated timed-out checks and tested the final changes to pickup size and angle separately.

- Accessed part and then all of HQ. Checked matching face and back dimensions, the light to the access panel, inspection by hover, hold, tap and keyboard, rotation and reduced motion. Auto matched Off for board sizing and scrolling. Verified that a steal started on the previously accessed copy in both seats and in Runner and Both sides replays. Rewind restored the original slot without another flight. At six sizes in both engines, stealing the last card kept the ice and lower hand steady. Off used the server as the origin.
- Checked 272 sabotage animations and 272 damage animations across live games and replays. Selected HQ cards and lost Grip cards left their own slots where visible. Hidden hands and R&D used anonymous backs. Verified the cuts, counts, destinations, rewind and reduced motion. Repeated sabotage with all four cards leaving HQ. At 1280 × 600 and 1440 × 900 the first frame matched a hovered or resting card within 0.04px.
- Checked 544 redraw views, including private and open hands, separate mandatory draws and interrupted playback. Verified the three-card Heist redraw in a two-seat fixture and solo play. At 540 × 720 one WebKit run measured 3.8px of drift as the hidden cards lifted. The repeat measured 2.46px and the new cards landed in their slots.

On portrait Chromium a damage flight can briefly cross the access artwork while the panel opens. The action buttons stayed clear. WebKit holds used simulated pointer events. No physical devices or screen readers were tested.

## HQ access and the decision panel · December 14, 2026

Ran partial and full HQ breaches across all 68 emulated layouts in Chromium and WebKit, including short landscape phones, all iPhone Duo sizes, folds, hinges, safe areas and both mixed inputs. All six reveal orders appeared. Compared Auto with Off, inspected the fan and changed settings mid-breach. Positions survived hiding and restoring the fan, stepping backward in replays and switching perspectives. Repeated with three identical titles, then with an agenda stolen before the next access.

Checked 408 live access prompts after shortening the lift. All 196 light paths reached the left edge of the card artwork and cleared the title and commands. Of 136 accesses left to play through, 128 lit the artwork from the fan and eight used the server when the fan scrolled out of view. Neighboring cards held still during 284 pulses. After a quick steal, the next card started within 0.3px of its old position in both browsers.

Early **Leave** actions, card inspection and reduced motion passed on all 68 layouts. Two folded layouts needed an earlier tap to verify inspection while the light was moving. WebKit holds used simulated pointer events. No physical devices or screen readers were tested.

At 1440×900 in Chromium, recorded both seats during sabotage. Two cards from HQ and two from R&D moved to Archives. The Runner saw only the counts and backs. The HQ cut started in the upper fan for the Runner and at the server for the Corp. Checked both mulligans and compared live draws, plays, installs, net damage and discards with the same moves in Both sides replays.

## HQ multiaccess and fan motion · December 14, 2026

Ran two breaches against three cards in HQ, accessing two cards and then all three. Checked 1,496 live states across the 68 emulated layouts in Chromium and WebKit, including short landscape phones, every iPhone Duo size, hinges, folds, safe areas and both mixed inputs. In 18 layouts Auto showed the fan during both breaches. Auto and Off matched for ice, installed cards, the lower hand and scrolling everywhere. Repeated the single-card walkthrough across all 68 layouts for 204 accesses. Checked anonymous backs, card details, the hand count, hover, hold, keyboard and rotation. WebKit holds used simulated pointer events.

In a three-card breach, each successive title received the same temporary handle. The pulse followed the current card and earlier reveals stayed in place. Repeated with three copies of one title in Chromium at 1440×900 and WebKit at 1280×720. Tested stealing the first agenda and accessing the next card immediately, then stealing the last agenda. Only the cards still in HQ turned back over.

With motion enabled, scrolling to HQ initially cut short 27 flips. Rechecked all 24 layouts with scrolling or offscreen targets after letting the turn follow the fan. Across the 68 layouts, all 680 turns rendered. The 255 visible accesses pulsed on the correct card. The 85 offscreen accesses used the decision panel. At 1440×900, ice stayed at 133px throughout 1,831 sampled frames. At 390×844 and 1024×768, Always kept the same fan height as the run started.

Replayed the three-card breach on all 68 layouts. Stepped in both directions with reduced motion, then enabled motion, rewound during access, switched between Runner view and Both sides and finished the breach. Ice, the lower hand and the fan held their sizes through all three accesses. Rewind and perspective changes left no stale faces or pulses.

Checked 816 live and full-information replay draws, plays and installs across the 68 layouts. Four Runner install flights had an offscreen rig at 568×320 and 812×320. Rechecked 18 layouts after fixing a jump when hovering during a draw. Surviving cards started within 1.4px of their old positions. At 1440×900 in both browsers, emptied and refilled the Grip, changed fan settings, resized mid-draw, rewound and enabled reduced motion. Also checked multi-card draws, damage and discards at desktop and phone sizes and both mulligans on desktop.

WebKit timed out during a rebuild at 768×1024 and the update notice intercepted a click at 1920×1080. Both passed on retry. No physical devices or screen readers were tested.

## Live Auto and the last card in HQ · December 14, 2026

Compared live Auto with the build before the opponent fan at 234 board states in Chromium and WebKit. Ice, installed cards, the lower hand, row heights and scroll ranges matched in both seats and full-information viewing. Opened the card reader during a choice at 1440×900 and 1920×1080. Auto hid the fan while the reader was open and restored it on close. At 1920×1080, the rig cards with the reader open went from 77px to 155px.

Ran HQ three times in each of the 68 emulated layouts, including short landscape phones, every iPhone Duo size, safe areas, folds, hinges and mixed input. Across 204 accesses with one card in HQ, Auto and Always kept ice, rig and lower-hand card sizes steady. Auto matched Off before, during and after access, with no added scrolling or overlap with the header. Checked private backs, inspection by count and by card, hover, hold, keyboard and rotation.

Measured 2,148 frames of live runs at 1280×720 and 1440×900. The reveal, pulse and return fit in the original 62px and 79px spaces. Ice stayed at 84px and 119px respectively. Stepped through the same access in both directions in Runner and Both sides replays at six sizes in both browsers. At 820×1180 in WebKit, the fan was absent in one early sample after rotation. It appeared once the layout settled on both repeat checks.

Repeated the live and spectator walkthroughs across all 68 layouts. The lower hand stayed the same size in 340 comparisons across 1,360 moves. All 1,632 replay states passed, including dense rigs and hosted cards. Rechecked draws, plays, installs, HQ pulse cancellation and reduced motion at 390×844, 1280×720 and 1440×900. WebKit holds used simulated pointer events. No physical devices or screen readers were tested.

## Grip and installed cards · December 14, 2026

Replayed a Server 1 breach from both seats at 12 sizes in Chromium and WebKit. At 1512×861 in Chromium, the three revealed Grip cards and two installed programs went from 127 and 76px tall to 103px each. The lower hand stayed at 173px. At 1280×720 the Grip and rig went from 100 and 76px to 88 and 90px. Tried six installed cards and a host at 11 desktop sizes, including 1081×1080. Both fit without scrolling. On nearly square boards, six cards can be slightly smaller than the Grip to keep the rig on one line.

Checked all 68 emulated layouts, including short landscape phones, every iPhone Duo size, folds, hinges, safe areas and mixed input. In 1,632 replay states, including 272 with hosted cards, the rig fit without scrolling or covering labels. Flipped seats, switched perspectives, sought backward and forward, hosted and removed cards, rotated, checked previews and opened card details. On the smallest mats, Always kept revealed cards at least 62px tall, up to 2px taller than installed cards.

In live play and full-information spectating, followed 1,360 moves across the same layouts. Switching between Auto, Always and Off left the near hand unchanged in all 340 comparisons. Rechecked HQ and Grip draws, plays, installs, the HQ pulse, rewind and reduced motion at 390×844, 1280×720 and 1440×900 in both browsers. WebKit holds used simulated pointer events. No physical devices or screen readers were tested.

Updated the hosted-card walkthrough to tap the card art separately from its host tab and check **Break all** on the remaining copy. At 568×320, one attempt missed a tap to run HQ and another timed out selecting a card. A fresh Chromium run passed all 24 scenarios across 1440×900, 390×844 and 568×320.

## Centered hands and Settings help · December 14, 2026

Checked all 68 emulated layouts in Chromium and WebKit, including short landscape phones, every iPhone Duo size, both hinge directions, safe areas and mixed input. In 2,448 replay states, the upper fan stayed within 0.02px of the board center and cleared the header controls. Drew cards, emptied and refilled each hand, flipped seats, switched perspectives and tried Auto, Always and Off. Card sizes in the opposite hand stayed within 0.02px. Checked private backs, previews, inspection by count and card, +N and rotation.

In Chromium at 1280×720 with ice installed, the upper and lower replay cards went from 73 and 156px tall to 106 and 124px. Flipped to put a five-card Grip at the top of another replay and it went from 67 to 100px. Tried long match and account names together at five desktop sizes from 1180×820 to 1920×1080. Titles wrapped to two lines and the fans stayed centered. Opened and dismissed Room settings from live and spectator headers at 1280×720 and 1440×900.

In live play and full-information spectating, changing the fan setting left the near card dimensions unchanged in 340 comparisons. Followed 1,360 moves across the 68 layouts, including emptying and refilling both hands. Chromium at 385×571 failed during card inspection and timed out capturing the error. At 720×540 the walkthrough timed out. Both passed in a fresh browser.

Exercised all five help buttons as a guest and signed-in player. Verified tap, hover, keyboard focus, Escape, rotation, saved preferences, motion overrides and mute. At 320×568 and 568×320, checked 240 translated tips across both engines and all 12 language packs. Four simulated download failures recovered through Retry. Chromium exposed the descriptions to the accessibility tree with the tips closed. A second tap on artwork help at 720×540 timed out once in Chromium and passed in a fresh session.

Rechecked live and replay HQ and Grip draws, plays, a Corp install, HQ access, rewind and reduced motion in both browsers at 390×844, 1280×720 and 1440×900. The pulse tracked the visible card and hidden cards stayed private. Two WebKit runs interrupted an account request on reload and passed after waiting for the first load. WebKit holds used simulated pointer events. No physical devices or screen readers were tested.

## Hand size and HQ access · December 14, 2026

Compared the near cards with Auto, Always and Off on all 68 emulated layouts. During live HQ access and full-information spectating from both seats, the maximum change in card width or height was 0px. Emptied and refilled HQ and Grip. With the same replay open at 1440×900, the near cards went from 120×168 to 145×203, matching Off. The 390×844 replay kept its 65×90 cards.

The Running tab initially clipped at 1440×900. Rechecked 20 heights from 600 to 1440 in Chromium and WebKit with empty servers, a root card, and a root with one ice. Auto kept the tab visible in all 120 checks. With Always and one ice it cleared the edge in all 40 checks, by 1px at 1280×651. At that size a lockdown required scrolling in both Off and Always. Opening the choice reader reduced near-card height equally in both modes.

Ran HQ access on all 68 layouts in both full-information spectating and forward replay. The accessed slot pulsed in 49 live views and 63 replays. The rest had scrolled out of view. All 63 visible replay pulses stopped on rewind. Checked seeks, private views and reduced motion. At 669×902 the replay prompt initially resized the target after the pulse started. After refitting on access, the slot stayed the same size throughout.

In both browsers at 390×844 and 1440×900, accessed the fourth card twice with another copy in the first slot. Only the fourth pulsed. Off suppressed the effect. Hiding the HQ icon synthetically left the card highlight without a connecting line.

Repeated the hand controls, previews, rotation, two draws and replay seat changes on all 68 layouts, comparing near-card dimensions through each fan setting. Chromium at 390×844 and WebKit at 951×620 and 385×571 timed out under load or during the rebuild and passed on retry. On the final build, repeated draws and plays for HQ and Grip and a Corp install at 390×844, 1280×720 and 1440×900 in both browsers. WebKit holds used simulated pointer events. No physical devices were tested.

## Opponent’s hand · December 14, 2026

Passed the hand walkthrough on all 68 emulated layouts above, including every Duo window, short landscape phones, safe areas, hinges and both mixed inputs. Played from each seat, drew twice and checked private views, both single-seat replays, Both sides and flipping the board. Verified Auto, Always and Off through rotation and reload. Checked the HQ and Grip counts, hidden sleeves, upright faces and previews, card details, +N, keyboard focus return, full log, Back and Forward. Six runs timed out during parallel checks or a rebuild and passed individually on the stable build.

Checked guest settings in all 12 translations at 320×568 and 568×320 in both browsers. Checked public and full-information spectators, switching seats and revoking full access with a card open at 390×844 and 1440×900. Scrubbed 94 replay positions in Chromium at 390×844, 669×902, 768×1024 and 1440×900. Prompts kept their space, the fan returned when it fit and the playback controls stayed in place.

With motion enabled, checked draws, plays and installs across the 68 layouts. Checked the opening deal, both mulligans, multi-card draws, damage and discards in seeded matches and replays on desktop and phone. In 568×320 landscape an install into a scrolled-away rig skipped its flight. On captured boards in both browsers at 1440×900, 390×844 and 568×320, exercised synthetic trash, sabotage, recovery, reveal, recycling and return events.

In WebKit at 1280×720, scrolling the recent log on the second animation frame interrupted four draws before the fix. All 12 live and replay draws finished across three repeats after the fix. Scrolling the board still stopped flights and restored the controls in both browsers. At 1366×768 under load, WebKit reported a completed draw with no sampled frames. All three isolated repeats passed.

Chromium holds used native touch events. WebKit holds used simulated pointer events with real taps for other controls. No physical devices were tested.

## Discord account help · December 14, 2026

On all 68 Chromium and WebKit configurations above, opened the shared Discord invite from both recovery forms and the blocked Google link screen. Each opened a new tab with no opener or referrer. Recovery inputs survived rotation, reloading the new tab, Back and Forward. Redeemed a recovery key on a disposable account.

Used a signed Google test token and intercepted the Discord invite. WebKit passed after correcting the simulated page’s viewport and history navigation. Live services and physical devices were not tested.

## Automatic Gmail linking · December 14, 2026

Both walkthroughs passed on all 68 Chromium and WebKit configurations above. A signed Google return opened an existing passwordless player account without prompting. Recovery signed out the other devices and cleared the link. Signing in with the same Gmail address linked the recovered account again. An admin still needed the game password and a wrong password was rejected.

Opened the operator contact link from the recovery form in a new tab. Verified the address was visible after reload, Back and Forward and the entered recovery key remained on the original tab. Eight WebKit runs initially interrupted a background account check when switching test cookies. Those cases passed after waiting for the check before switching.

[Server checks](tests/server/emailAccount.test.ts) cover password and recovery-key preservation on first link, separate guest seats, conflicting Google identities, address changes, Gmail aliases, Workspace and third-party mailboxes. Used disposable accounts and locally signed Google tokens. Fold and safe-area overrides applied to the game tab. The separate contact page used the browser’s default display settings. Live Google sign-in, physical devices and screen readers were not tested.

## Sign-in and recovery without Cloudflare Access · December 14, 2026

Two walkthroughs passed on all 68 Chromium and WebKit configurations above. Opened an old signup link as a guest, dismissed sign-in, requested and changed the verification address, redeemed an email token and acknowledged the recovery key. Checked the Google display-name form, password linking and rejection, and returning to guest play.

For an account without a password or a linked Google identity, the dialog offered recovery even when Google also requested mailbox verification. It rejected an invalid key, retained input through rotation and recovered the original account with its saved key. Checked that opening the game cleared the email address stored by older clients. [Server checks](tests/server/emailAccount.test.ts) also verify that a matching email cannot claim the account.

Used disposable accounts, simulated Google and outgoing mail, and emulated displays. WebKit required an HTML navigation for the simulated provider redirect. Both full walkthroughs passed after that adjustment. Live providers, physical devices and screen readers were not tested.

## Move authorization and reconnects · December 14, 2026

Repeated the [paired comparison](#move-transactions-and-board-delivery--december-14-2026) against `27082ae8` with spectators enabled. Both seats’ full views matched after each decision. All 240 warm moves used 10 statements, down from 11. Combining authorization and retry lookup removed one sequential wait. Five groups take the move through commit and one checks the board and its local recipients.

| PostgreSQL response delay | Previous acknowledgement, median / p95 | Revised acknowledgement, median / p95 |
| --- | --- | --- |
| None added | 8.43 / 22.03 ms | 8.53 / 23.73 ms |
| 2 ms timer per response chunk | 26.95 / 39.07 ms | 24.29 / 41.90 ms |

With the timer, the proxy saw seven groups on the previous build and six on the new one in 119 of 120 pairs. It counted an extra group on the new build once. Without the timer it counted an extra group nine times before and six times after. Replies sometimes arrived before the next pipelined statement reached the proxy. These local timings do not establish a production latency gain.

[Replica checks](tests/server/replicas.test.ts) held a move on the match lock, dropped the original socket and retried on another replica before commit. The opponent received the new board and the retry confirmed the same revision. Expiry during a stalled receipt write rolled back both the position and the receipt even after disconnect. A revoked session waiting on the account lock was rejected without waiting for the receipt lock. Read-only recovery found 19 unchanged saves, 53 with refreshed choices and none blocked.

## Preparing both players’ boards · December 14, 2026

Repeated the [two-server comparison](#move-transactions-and-board-delivery--december-14-2026) against `68b012f9` with spectators enabled. Both players’ views matched after every move. Across 120 warm decisions (52 Corp and 68 Runner), a separate count of engine projections found one acting-seat view before the move and four views afterward. Previously the engine built all four twice. Reopening revision 1 in a fresh store and playing the next decision took one read of the replay steps, down from two.

Both builds issued 11 statements in seven groups for all 120 moves with a 2 ms timer on PostgreSQL responses. Median WebSocket acknowledgement was 25.69 ms before and 25.40 ms after. Without the timer it was 6.35 and 6.43 ms. Neither run establishes a latency improvement.

- [Move storage](tests/server/moveStorage.test.ts) checks that a pending or rolled-back frame cannot be published. Off-turn preferences preserve the saved build until the next decision.
- [Admin access](tests/server/adminAccess.test.ts) checks that a late permission read failure withholds both players’ boards and still confirms the saved move. Separately injected a failure at the end of the read transaction. After retry each seat and the admin received exactly one update.
- [Spectating](tests/server/spectating.test.ts) verifies identical player tabs, separate public and private spectator perspectives and no player controls or invitation keys in the spectator views.

Read-only recovery found 19 unchanged saves, 53 with refreshed choices and none blocked on both builds. The browser controls and wire format are unchanged.

## Move transactions and board delivery · December 14, 2026

Compared with `7b368187` using two local Bun servers and disposable PostgreSQL schemas. Each server hosted both signed-in seats. A temporary Unix socket proxy counted statements and outstanding requests on the gameplay connection. Used the [starter fixture](bench/archiveFixture.ts), alternating which server acted first. Matched the seat and action for each decision and checked delivery to both seats. Discarded 20 warmups and measured 120 pairs per condition.

| PostgreSQL response delay | Previous acknowledgement, median / p95 | Revised acknowledgement, median / p95 |
| --- | --- | --- |
| None added | 5.92 / 10.18 ms | 5.49 / 8.84 ms |
| 5 ms timer per response chunk | 103.98 / 124.80 ms | 54.77 / 73.24 ms |

The warm path went from 14 statements to 11. With the delay the proxy saw 14 sequential waits before and 7 after in every pair. Without delay it saw 8 groups in three revised samples because replies could arrive before the next statement reached the proxy. The timer can overshoot. These timings exclude cold recovery, lobby activity changes and production load.

[Replica checks](tests/server/replicas.test.ts) cover a revocation while waiting on the account lock, replaying a receipt on another pod and reconnecting only the affected table after repeated delivery failures. A separate one-time failure after commit confirmed the move, delivered revision 1 to the opponent and returned the same revision on retry. [Spectator checks](tests/server/spectating.test.ts) cover a revoked session and an invitation removed in a second write within the same transaction. [Room activity checks](tests/server/roomActivity.test.ts) verify board delivery before the directory update on both pods. No UI controls or layouts changed.

## Lobby viewing with invite-only seats · December 14, 2026

- On the 68 Chromium and WebKit layouts above, switched to **Invite only** with a fresh account and after creating a public room. **Who can watch** stayed on **Anyone**. A second account used **Watch room** and followed the deal. It could neither take a seat through the listing nor see the players’ hands.
- Checked saved **By link** and **Off** choices, hidden-card permissions, cancellation, failed creation, reload and rotation. Checked all 12 translations on 320×568 and 568×320 in both browsers. Used emulated displays and disposable accounts. Physical devices and screen readers were not tested.

## Archives in puzzle setup · December 14, 2026

- On all 68 Chromium and WebKit layouts, added two copies of the same card to empty Archives, changed **Faceup** on one and checked both labels. Exercised touch, mouse and keyboard, rotation with the editor open, reordering, reloading the saved draft, moving a card through HQ and Undo.
- Verified the Runner preview showed a card back for the facedown copy on all layouts. A separate desktop check confirmed the Corp could see both cards and distinguish the facedown copy. Used emulated displays. Physical devices and screen readers were not tested.

## Remembered room settings and private seats · December 13, 2026

- Exercised **Create room** on all 68 Chromium and WebKit layouts above. Checked the initial public room, the **By link** default for invite-only seats, all viewing and hidden-card choices, chat, decklists, side and format. Confirmed that a private viewer choice survived creating a public room. Tested rotation, dismissal, reload, failed creation and retrying a failed settings lookup without exposing a public fallback.
- Verified that the last successful setup followed the account into another browser session, that a second account started fresh and that custom titles stayed with their rooms. Checked all 12 translations on 320×568 and 568×320 in both engines.
- With invite-only seats and **Anyone** watching, used **Watch room** before the deal and **Watch** from **Watch live** during play. The lobby viewer could follow the deal without seeing either hand or taking a seat. A player with the invite could join. Checked that **Off** and **By link** kept lobby viewing locked.
- Used isolated test accounts and emulated displays. Physical devices and screen readers were not tested.

## Inactive multiplayer listings · December 13, 2026

- Checked **Show inactive**, counts and empty states in **All**, **Open seats** and **Watch live** on all 68 Chromium and WebKit layouts above. Tested touch, mouse, keyboard, rotation, joining by invite, returning to a personal game and keeping the filter selected during a waiting-room visit. The lobby pagination walkthrough also passed on all 68 layouts.
- Watched public tables leave and reappear as seated players disconnected or returned. An old game reappeared on the next move. Private listings kept presence hidden, and undated rooms remained accessible. Advanced the browser clock to check the 15-minute cutoff and a shrinking last page. Checked all 12 translations of the controls and waiting-room notice at 320×568 and 568×320 in both browsers.
- Used disposable accounts and emulated displays. Physical devices and screen readers were not tested.

## Timestamp defaults by log width · December 13, 2026

- On the 68 emulated Chromium and WebKit layouts above, opened the log without a saved preference. Checked that rotation kept the choice in place until the log reopened and that neither opening nor resizing wrote a preference. Checked saved choices after reload and in replay, both clock formats, board pips, repeated actions and expanded receipts. The default was **Off** at 479 CSS pixels of event width and **Full log only** at 480 and 481, both with and without a card preview. Filtering out the preview left the choice unchanged. Physical devices were not tested.
- Compared 781 event rows from four simulated matches in English and all 12 translations, with timestamps off and with both clocks. At 480 px and 16 px type, 12-hour times increased mean row height by 3–4% across languages. Multiline rows rose from 3.2% to 14.2% in French and from 5.8% to 18.4% in Russian in WebKit. At 17 px type and the same width, 26.6% of Russian rows wrapped in WebKit. No horizontal overflow. Also measured widths of 479, 481 and 520 px.

## Full log only timestamps · December 13, 2026

- Exercised all three timestamp choices across the 68 Chromium and WebKit layouts above. Checked the full log and board in live play and replay, both clock formats, repeated actions and individual draws. With **Full log only**, the board had no clock column and the diamond still opened the time tooltip. Checked that the selected mode survived reload and that existing on and off preferences kept their behavior.
- On the 23 layouts with a live board log, checked reading position, expanded receipts and **Latest** after a turn change and switching timestamp modes. The same row moved less than 1 px across the turn and at most 2.3 px when hiding the clock column on the stacked fold with enlarged text. Checked the header and filters with each mode in English and all 12 translations. Tested selection with touch and keyboard, dismissal, rotation and the turn filter, search, **Highlights** and **Detailed log**. Physical devices were not tested.

## Match log clock format · December 13, 2026

- Exercised **Browser default**, **12-hour** and **24-hour** in Settings across the 68 emulated layouts above. Checked individual and repeated actions in live and replay logs, hidden timestamps, pip and clock tooltips, expanded receipts and persistence after reload. Checked reading position through a turn change and return to **Latest** on the 23 layouts with a live board log.
- Checked US and UK browser defaults with English and all 12 translations, including a game language different from the browser’s. Checked midnight, noon, repeated hours at the end of daylight saving time and missing timestamps. Measured both Settings selectors across 22 widths in Chromium and WebKit. Physical devices and OS clock preferences that the browser does not report were not tested.

## Match log diamond tooltips · December 13, 2026

- Exercised both timestamp settings across the 68 emulated Chromium and WebKit layouts. Checked the diamond and clock hit areas, hover, keyboard focus, touch, Escape and scroll dismissal. Compared times for grouped gains and individual draws during play, after reload and while seeking in replay. Checked rotation with an expanded receipt and the reading position and **Latest** control on all 23 live log layouts.
- In both browsers, checked English and all 12 translations at 15 dialog sizes and two narrow board widths. Checked UK English, Canadian French and European Portuguese date and time formats. Verified spacing between the time zone and the hour in Simplified Chinese.
- With a controlled clock, checked that an open tip updates after five seconds, at one minute and at one hour. Covered missing, identical and future times, repeats across midnight and daylight saving time, and the absence of relative times after a match and in replay. No physical devices or screen readers were tested.

## Match log timestamps · December 13, 2026

- Checked all 68 emulated Chromium and WebKit layouts above. Enabled timestamps in the full log, compared repeated actions and separate draws with server times during play, after reload and in replay, and switched times off again. Opened and dismissed tips with touch, mouse and keyboard, expanded receipts and rotated touch layouts.
- On the 23 layouts with a live board log, the first visible row stayed within 1 px across a turn change. An expanded receipt remained open after toggling timestamps and **Latest** showed new activity and returned to the newest row. Enlarged text on the stacked hinge to make the log scroll.
- Checked the heading, switches and time ranges in English and all 12 translations at 15 widths in both browsers. Covered midnight, a repeated hour at the end of daylight saving time and missing times. A rapid second tap failed to dismiss one Chromium replay tip on the first run. The retry passed. All 33 narrow or rotated layouts passed again after adjusting the header, with 320 ms between taps. Physical devices were not tested.
- [Recording](tests/server/playback.test.ts) and [log history](tests/ui/rejoinLog.test.ts) checks cover reconnects, rewinds, missing moves, export and invalid dates. Reran the full suite with six workers after hitting the local database connection limit. All 2,995 tests passed.

## Discord invitations · December 13, 2026

- All 68 emulated Chromium and WebKit layouts passed. Opened **Join Discord** from the one-time Multiplayer tip, Field guide search, the bug report form and both sign-in prompts. Checked rotation with the tip and a draft open, dismissal, reload, Back and Forward. The tip stayed within the top pane on stacked displays. Empty and populated signed-in lobbies had no Discord button.
- Checked all 12 translations on 320×568 and 568×320 in both browsers, including What’s new. In two simultaneous Chromium sessions for the same account, only one showed the invitation. A fresh session did not repeat it.
- Intercepted the outgoing invitation in the browser to verify its exact URL, separate tab, absent referrer and null opener. The report draft and room code stayed in the game. Verified the destination, unlimited uses and no expiry separately through the Discord API. The walkthrough did not join the server or submit a report. No physical devices or screen readers were tested.

## Multiplayer join banner · December 13, 2026

- All 68 emulated Chromium and WebKit layouts passed. Checked private and public rooms, dismissal, return, departure and rejoining. An incoming join preserved a focused search and a pending solo decision. Checked rotation, Back and the absence of duplicate notices inside the room, on Ready and after reload.
- On 320×568 and 568×320 in both browsers, checked all 12 translations, long titles, two pending joins, an open dialog with typed text and returning after the deal.
- Verified the join chime by observing the two scheduled Web Audio tones with hardware output silenced. Checked mute, zero Effects and the background setting with simulated tab visibility. Physical devices, audible output, screen readers and OS background suspension were outside the checks.

## Multiplayer directory and waiting room activity · December 13, 2026

- The room walkthrough and [lobby pagination](tests/audit/lobbyPages.mjs) each passed all 68 Chromium and WebKit layouts above. Checked rooms with zero, one and two selected identities, online and offline seats, spectator counts, filters, ordering after reconnect, settings, rotation, joining, readiness, leaving and closing. Opened spectator chat, watched a live game, resumed a match and reviewed a rematch offer. Checked Back and closure notices. Scrolled controls clear of the simulated safe areas.
- Checked all 12 translations, long titles, undated rooms and private invitations at 320×568 and 568×320 in both browsers. Verified that a seated visit renews the room and that renewal stops in a hidden tab or after returning to the directory. The timer check used simulated visibility changes and a shortened interval. No physical devices or screen readers were tested.
- [Database and socket checks](tests/server/roomActivity.test.ts) covered the 24-hour boundary, legacy grace period, spectator exclusion, locked rooms, live and finished matches, accepted rematches and closure across two replicas. Used disposable schemas and advanced the expiry clock.

## Profile motion · December 13, 2026

The [player card](tests/audit/playerCard.mjs) and [artwork](tests/audit/playerArt.mjs) walkthroughs passed with motion enabled across all 68 emulated layouts. Checked record filters and totals, recent games, opponent links in both lists, sharing and revocation, artwork zoom, rotation and focus on return. A Chromium tap at 667×375 timed out and passed on retry. The rotating stats chevron’s box briefly extends into the padding on narrow Chromium screens, without page overflow. No physical devices or screen readers tested.

Checked the owner and visitor views, privacy controls and artwork editor in all 12 translations at 320×568, 375×667 and 568×320 in Chromium and WebKit. Sampled the preview cards throughout the deal animation at six sizes. Both sides stayed within the table and cards didn't overlap.

Repeated rapid selections, save and cancel at 1440×900, 390×844 and 568×320 with motion enabled, system reduced motion and in-game Reduce motion. All 18 cases passed. Delayed image decoding preserved the previous backdrop’s crop. A newer choice superseded a pending one and either motion setting stopped the fade immediately.

## Identity backdrop · December 13, 2026

All 68 emulated layouts passed in Chromium and WebKit. Compared both player headers before and after the lighter fade. Text, art and control bounds stayed the same. Opened both identities and player portraits, expanded the compact panels and checked rotation, keyboard focus and mixed input. Reviewed six card faces at desktop and phone sizes, including long titles and bright artwork. Checked campaign shading with the portrait selector only. No campaign playthrough or physical devices.

## Shared test helpers in the integration image · December 13, 2026

Reproduced [release 230’s missing restore helper](https://github.com/PenguinToast/trace-seven/actions/runs/49166403989/job/151246868619) in a local copy of the integration stage. With the full test tree from the Docker build context, all 481 Node server tests passed against disposable PostgreSQL. Bun passed 37 server checks and 153 recovery and tracing checks. All 57 deployment tests, type and translation checks and the release history check passed. Used Node 22.23.0 and Bun 1.4.4 on macOS with packed media and production dependencies. The Linux Docker build and deployment require CI.

## Timing on the first action after resuming · December 13, 2026

Continued a version 7 puzzle locally with the original seed, opening position and nine recorded moves, leaving Stop at all windows and Pause next on. The first new install offered a payment choice. Paid for The Twinning from the pool, then used the three credits on Paladin Poemu and one from the pool to install Buzzsaw. Compared all nine moves after each step and replayed the 22-step solution to a win. Reopening the draft, explicitly requesting payment choices and restarting the recording also passed. Only hint and insight text was substituted for local publication checks. No player data was changed.

The [match recovery checks](tests/server/fundingRecovery.test.ts) exercise a new click action and a paid ability, an ongoing search and a partly assigned payment. The [recorder](tests/server/puzzleAuthorPlay.test.ts), [opponent decision](tests/server/puzzleDecisions.test.ts) and [migration](tests/server/puzzleSolution.test.ts) checks preserve older timing switches and open questions for both players.

All 2,987 tests and 54 official solutions passed. All 72 local saves remained playable. Checked types, all 12 language packs, release history and the built game on port 4310.

Resumed a solver recording with an earlier automatic payment, chose the pool for the next install, rotated with a partially edited split and continued play. Also resumed an opponent opening, recorded the pool payment and replayed it with the earlier replies unchanged. Both walkthroughs passed in English on all 68 emulated layouts and at 354×604 in both browsers. Checked What’s new on the same layouts in English and sampled all 12 translations. Physical devices and assistive technology remain untested.

## Removed cards in puzzle setup · December 13, 2026

The editor passed all 68 emulated layouts and 354×604 in both Chromium and WebKit. Added copies to both removed piles, opened them from the board and moved cards to and from Archives and the heap. Earlier action counts followed the selected copy through reordering identical cards, switching turns, rotation and reload. Deleting the last copy cleared its counts and hid the empty pile. Both browsers also passed read-only preview and return to editing at 390×844, 568×320 and 1280×720.

Intel and opponent reply conditions passed the same 70 configurations in English. Checked names, types, positions, counts, presence, absence, empty piles and clearing a host selection. Checked both dropdown labels again with the built stylesheets at 320×568, 390×844 and 1440×900 in both browsers.

Checked the pile labels, board links and Earlier actions in English and all 12 translations at 320×568 and 568×320. Opened and dismissed What’s new in English on all 68 layouts and sampled all 12 translations across them. Physical devices and assistive technology remain untested.

The [turn history tests](tests/server/puzzleTurnHistory.test.ts) compare a live MirrorMorph turn with a puzzle after both action sources leave the game, including after restore. A separate restore check kept two abilities on the second of two identical removed copies. All 2,982 tests and 54 official solutions passed. All 72 local saved games remained playable. Checked types, translations, release history and the built assets served on port 4310.

## Corp portraits and live multiplayer · December 13, 2026

- Exercised all 68 emulated layouts in Chromium and WebKit. Selected the six Corp illustrations and printed cards, switched filters, cancelled, saved, reloaded and checked the public profile and waiting room. Opened both players’ portraits during play, rotated with a portrait open, inspected the identity separately and expanded compact seats. A change in another tab reached both players and the spectator. Finished replays had no player portraits.
- Checked the gallery, privacy notice and live seats in all 12 translations at 320×568, 568×320 and 390×844 in both browsers. Repeated the artwork walkthrough including guest Settings in seven layouts. Three WebKit landscape cases timed out and passed in a fresh browser. No physical devices or screen readers were tested.
- Simulated long names with tags, inactive identities and ability counters in English, German and Japanese. On the smallest panels two indicators can reduce a handle to an ellipsis. The portrait dialog and expanded seat still show the full handle. Counters and identity controls remained accessible.

## Puzzle action history and setup help · December 13, 2026

The following checks passed on all 68 emulated layouts and at 354×604 in both Chromium and WebKit.

- Search all five Turn history sections, including an empty result. Find an ability by its extra effect, inspect its cost, select both abilities on one copy and distinguish two copies. Change counts, mix basic and card actions, set the mark, switch opening sides, move and host cards, remove a copy, undo, save and reload.
- Open and dismiss the heading and ability tooltips in the picker and selected rows. Check scrolling, focus and rotation. Verify the picker, counts and ability help in English and all 12 translations at 320×568 and 568×320.
- Open Starting position and Counter total help by hover, touch and keyboard. Dismiss with Escape, edit hosted-card conditions, open the nested card picker and check ice ordering. The English counter label fits on narrow screens.

Four Chromium history runs timed out after reload and passed on retry. The Intel and condition checks used an isolated build with the final stylesheet, followed by checks on the rebuilt checkout at 1440×900 and 568×320 in both browsers. Those panels were checked in English. No physical devices or assistive technology were tested.

## Multiplayer waiting room portraits · December 13, 2026

- Passed all 68 emulated layouts in Chromium and WebKit. Checked a visitor’s view, open seats, switching sides, ready and cancel, changing a card back, room chat and the separate deck identity. Names up to 24 characters fit. Both the portrait and name opened the same public profile. Changing to Link only removed the link and invalidated the old URL. The portrait stayed visible with Link only and Private.
- Checked the portrait disclosure in Personalize and Privacy and the room in all 12 translations at 320×568, 375×667 and 568×320. Some initial translation runs timed out on repeated connections. All passed with rotation on a single connection per language. The card back edit icon extends into the seat padding and stayed within the seat in all layouts. No physical devices or screen readers were tested.

## Runner portraits and personalization · December 13, 2026

- The [artwork walkthrough](tests/audit/playerArt.mjs) and additional portrait checks passed across all 68 emulated Chromium and WebKit configurations. Checked all six new portraits, original artwork and identity cards, all four selectors, both table previews, zoom, rotation, cancel, save and reload. Opened a public profile and revoked access. Checked that only guests have the two artwork pickers in Settings and started a guest match.
- Checked the editor in all 12 translations with 24-character names on both engines at 320×568, 375×667 and 568×320. No physical devices were tested. Two Chromium Duo runs and three translated landscape runs passed on retry after timeouts. WebKit at 375×667 passed after the test database ran out of connections on the first attempt.

## Turn history and payment timing · December 13, 2026

The following checks passed on all 68 emulated layouts above, including both browsers at every iPhone Duo size and the short landscape phones.

- In Goal & setup, add, count and remove earlier actions and events from this turn and the previous turn. Set and clear a mark. Mark a specific hosted copy as installed and its ability as used. Set uses on an identity and scored agenda, rotate, change the starting side, save and reload.
- Set independent starting timing for each side. Check Smart, Always, Stop at all windows, Run begins and the Runner’s program review. Check help, rotation, dismissal, keyboard focus and persistence. Record, undo and redo the solver’s choices.
- Record an opponent’s timing change and exact payment. Reopen Edit reply, check the saved split, select Suggested, edit the amounts and verify the winning line. Publish three sample lines locally and replay as a guest. Check that the opponent’s timing stays private and the solver’s settings survive playback.
- In a two-player match, change payment timing through the menu and the board. Check help, rotation, switching modes and reload. Install The Twinning with Paladin Poėmu available. Confirm that Smart pauses with the usual split and no strategy hint. Clear the amounts, return to Suggested and pay from the pool. Check the subsequent counter and the other player’s view.
- Check the four updated highlights, scrolling, rotation and dismissal in English and a second language per layout, covering all 12 translations.

Some concurrent runs hit test-server connection limits or page-load timeouts. The affected layouts passed on retry. Gameplay was tested in English. No physical devices were tested.

## Puzzle openings and credit choices · December 13, 2026

The following walkthroughs passed on all 68 emulated layouts above, including both browsers at every iPhone Duo size and the short landscape phones.

- Set either side to open, edit its clicks, reload, enter recording from both controls, record an opening reply and resume a draft containing only the opponent’s move. Verify a win for each solver. Publish a Corp-first puzzle locally and watch its winning line as a guest.
- Toggle manual credit choices in Timing, dismiss help, undo the change, reload, select a legal split and replay it. Check the private install warning, Clear, Suggested and individual amounts. Pay from the pool to install The Twinning, then spend from Paladin Poėmu and verify the power counter.
- Filter and search the live and replay logs for either opening side. Open the full turn and rotate with the log, setup, opponent prompt, Timing or payment selection open.
- Restart after the opponent acts. Verify that Step back becomes available only after a solver decision. Use it, select either turn in Rewind, rotate with the selection open and rewind to the opening. Check the turn labels and controls again.
- Open, rotate and dismiss What’s new in English and a second language per layout. The rotation covered all 12 translations.

Both browsers also published and replayed all three sample solutions as a guest at 1440×900 and 568×320. Checks included desktop keyboard, touch and mixed input. The WebKit 1280×600 log and Chromium 669×867 folded release dialog passed on retry after initial load timeouts. Gameplay was tested in English. No physical devices were tested.

## Player card and artwork editor · December 12, 2026

- The [profile walkthrough](tests/audit/playerCard.mjs) and additional banner and gallery checks passed on all 68 emulated Chromium and WebKit configurations. Checked the owner and visitor views, records, filters, empty states, games, replays, solo progress, creations, privacy preview, link rotation and revocation.
- Selected all four location banners. Saved a banner and a different playmat, reloaded and checked the shared profile. Checked that the preview and Save stayed on screen as the gallery scrolled, including after rotation and in the active pane on foldables. Tried both sides, the full artwork dialog, cancellation and reverting edits.
- Rechecked the profile actions across all 68 configurations after adjusting button widths. Checked all 12 translations in Chromium at 320×568, 375×667 and 568×320 with 24-character names.
- In seven phone and desktop configurations checked keyboard focus after Escape, stale privacy edits in another tab and opponent links in both lists. The full walkthrough used English. No physical devices were tested.

## Netrunner location playmats · December 12, 2026

- All 68 Chromium and WebKit configurations passed the playmat walkthrough. Selected each location, checked both preview sides, opened and dismissed the full artwork, rotated with the dialog open, and tested cancellation, saving and reloading. Checked original backgrounds and Plain, signed-in and guest Settings, and the thumbnail and full-size media paths.
- Checked the local player's chosen scene in a multiplayer game and replay while the other seat kept its own background. With animation enabled in Chromium, only Mumbad among the four new locations had rain.
- Rechecked board shading and empty Runner rig labels on the final build in all 68 configurations. Also checked labels with cards installed at 320×568 and 1366×768.
- Checked all 12 translations of the new locations, captions and artwork controls in Chromium at 320×568 and 568×320. The full walkthrough used English and emulated devices. No physical devices were tested.

## Illustrated card backs · December 12, 2026

- All 68 emulated Chromium and WebKit configurations passed a focused artwork walkthrough. Checked all four new designs on both sides of the profile preview, rotation, cancel, save and reload, Settings, and the multiplayer room picker. WebKit at 1280×600 passed on retry after waiting for the Settings save to finish before navigating.
- Dealt different backs to each seat and checked a facedown Corp install in live play, while spectating and in the replay. Across the layouts, 66 installs were sideways ice and two were upright. Verified all six illustrated backs against the built media inventory.
- After restarting the local game, opened a public opponent from three finished games in both lists. The saved replays showed all four new designs. The walkthrough used English and emulation. All 12 language packs passed the language check. No physical devices or translated layouts were tested for the new artwork.

## Opponent profile links · December 12, 2026

- The [opponent link walkthrough](tests/audit/opponentLinks.mjs) covers Recent games, Match history, saved results after replay expiry, and multiplayer rooms. Opened a public opponent in a new tab, checked the visitor view, and used the row to expand a game, resume, open the result and play the replay. Checked rotation with an expanded row and a 24-character name.
- Switched the opponent to Link only and Private. Checked plain names, revoked access, Back and Forward. Additional Chromium checks at 320×568 and 1366×768 confirmed that returning to the history tab removed a revoked link. Server tests covered renames, name reuse and link replacement.
- All 68 emulated Chromium and WebKit configurations passed, including landscape phones, the ten Duo sizes, folds, safe areas and both mixed inputs. The full walkthrough used English. In Chromium at 320×568 and 568×320, both lists and the Public privacy description fit in all 12 translations. No physical devices were tested.

## Player profiles · December 12, 2026

- The [profile walkthrough](tests/audit/playerCard.mjs) passed on all 68 emulated layouts and input configurations above. It covers the account panel, side and identity filters, totals, empty records, solo progress, a published puzzle, recent games, results and replays, saved results after expiry, and navigation back to the profile.
- Started private, previewed unsaved sharing choices, copied and replaced a link, opened it as a guest, followed a public waiting-room name and returned to private. Checked which fields appeared at each step and that old links stopped working. WebKit at 1366×768 passed on retry after a guest page timed out during a rebuild. Additional checks covered the identity menu with five choices, keyboard focus after cancelling and a stale save in a second tab. The warning scrolled into view and the newer private setting survived.
- The [artwork walkthrough](tests/audit/playerArt.mjs) sampled every gallery, both preview sides, the plain background, cancellation, saving, reloading, rotation and a real guest match. Checked that the selected sleeve and playmat appeared on the board. Chromium at 568×320 passed on retry after a transient viewport mismatch on the Skirmish screen. The guest walkthrough now opens Settings from Home. Controls were scrolled clear of emulated notches before measuring.
- Checked German, Russian and Japanese in both browsers at 320×568 and 568×320 with 24-character names. Checked all 12 language packs for completeness. The full walkthrough used English. No physical devices or other translated layouts were tested.

## Discard pile shortcuts · December 12, 2026

- Both piles passed all 68 Chromium and WebKit profiles above, including the ten ordinary Duo layouts, short landscape, fold and safe-area overrides, and both mixed inputs. Rotated ordinary windows with the pile open and checked dismissal and reopening with touch, mouse and keyboard.
- In Pocket Change, opened Archives from the turn panel, dismissed and reopened it, inspected Petty Cash and returned to the pile. Playing the archived copy left the copy in HQ untouched. With two eligible copies and an unrelated discard at 390×844 and 1920×911, the button showed two available. It disappeared after playing the second copy.
- Used The Back and Buffer Drive to choose from the heap. Returned from the automatic chooser to the board, opened the heap from the panel and selected the intended card. Checked a long single title and two eligible cards. Escape returned keyboard focus to the shortcut.
- Opened the English field guide and release note, checked the new text and dismissed each dialog across the same profiles. WebKit at 1440×900 passed on retry after a startup timeout. The language check covered all 12 translations. No physical devices or translated layouts were tested.

## Skirmish Corp credit decisions · December 12, 2026

Replayed the three credit streaks from the previous audit. Counts include every basic credit click taken with at least 14 credits.

| Deal | Before | After | Credit clicks at 14+ | Decisive change |
| --- | --- | --- | --- | --- |
| `corp-cycles-215` | Lost turn 24 | Won turn 19 | 24 → 0 | Build two layers against a bypass and threaten the smallest agenda in a hand full of agendas. |
| `corp-idle-235` | Won turn 20 | Won turn 14 | 16 → 1 | Replace a duplicate income asset in the scoring remote. |
| `corp-idle-779` | Lost turn 23 | Won turn 19 | 16 → 5 | Rez Spin Doctor while the Runner is tagged. Two of three cards left in R&D deal lethal damage. |

- Used the [retry audit](AI-archive.md#avoiding-repeated-failures) with both versions of the Corp, the same rules and Runner from `9ba97e51`. All 4,500 deals finished with each version. Basic credits fell from 39,463 to 39,123, including 1,847 to 1,473 at a bank of 14 or more. Nine-click streaks fell from nine to two. The Corp won both remaining cases (`corp-forward-602` and `corp-confirm-419`), where HQ held agendas behind stronger protection than the remote. Five purge and four reinstall flags remained.
- Used `corp-cycles`, `corp-idle`, `corp-tempo` and `corp-forward` during development. Lowering the threshold for speculative draws too lost 18 more games than the baseline and exhausted R&D eight more times on those 3,600 deals. Kept the higher draw threshold. On the separate 900 `corp-confirm` deals, high-bank credits fell from 373 to 310 and wins went from 509 to 511. Across all five sets, wins went from 2,479 to 2,481 and losses to exhaustion from 82 to 83. These results show less stalling without establishing a change in playing strength.
- Opened, scrolled and dismissed the release notice in an isolated fixture in English and all 12 translations on the 68 Chromium and WebKit profiles above. Checked rotation in ordinary windows, safe panes, keyboard controls and focus return. No physical devices tested.
- All 2,953 tests passed on a full rerun after a guest account test hit a broken pipe. Checked the build, release history, 12 language packs, 54 puzzle solutions and 72 local saves. Verified the restarted server served the new build.

## Skirmish Corp defenses and scoring · December 12, 2026

- Compared both pilots before and after the change on the same rules and 1,800 deals. Used the [retry audit](AI-archive.md#avoiding-repeated-failures) with `corp-cycles` and `corp-idle`. All games finished. Corp flags fell from 14 to 6. Three credit streaks, two forced returns to HQ and one purge streak without replacement ice remain. Corp wins rose from 962 to 971. Both seats changed, and these deals helped find the fixes, so this is not an independent strength test.
- In `corp-cycles`, deal 236 went from six consecutive purges to two on separate turns. The Corp won four turns earlier. Medium won deal 480 by purging to restore a scoring remote. Hard won deal 530 on turn 22 after freeing the remote instead of exhausting R&D on turn 31.
- All 2,945 tests passed in the shared checkout, including the media checks that needed the full local art library. Verified the build, release history, all 12 language packs, 54 puzzle solutions and 72 local saves.
- Checked the Corp release notice in English and all 12 translations in an isolated fixture on all 68 emulated Chromium and WebKit profiles. Text remained reachable through ordinary rotation, closing, keyboard reopening and Escape with focus return. Display and safe-area overrides stayed fixed. Physical devices and live accounts were untested.

## Skirmish run planning and repeated decisions · December 12, 2026

- Replayed four failed trips through the same HQ defenses and a fifth after another ice was installed. Hard chose to build its rig in each position. It kept the earlier two-access run and preferred to install and draw when given enough credits for a single blind access.
- Both 900-game [retry audits](AI-archive.md#avoiding-repeated-failures) finished, using prefixes `retries-1212` and `retry-check`. The longest game took 630 decisions. Eleven games triggered review. Repeated stops spent tags or Corp resources, or involved a random discard. In the first sample, deal 98 went from 20 stops by one piece of ice to two stops in the entire game and a Runner win on turn 11.
- All 2,927 tests, 54 bundled puzzles and 72 local save checks passed. Checked release history, the build and all 12 language packs.
- Opened the release notice in an isolated fixture with the game’s controls, styles and fonts on all 68 emulated Chromium and WebKit profiles. Checked wrapping and reachability in English and all 12 translations, rotated ordinary windows, closed and reopened by keyboard, and checked Escape and focus return. Display and safe-area overrides stayed fixed. No physical devices or live accounts were used.

## Runner payments and public puzzle activity · December 12, 2026

- Played through the Runner’s credit choice with a Stealth ability still in the stack. Toggled manual payments, restored and adjusted a suggested split, paid from duplicate cards and checked both balances and what the Corp could see. The [payment checks](tests/engine/paymentPriority.test.ts) also cover a deck with no Stealth cost, forced splits, rewards and upkeep. Restored a pending split and replayed a solution from before the payment change.
- Opened official and public Community puzzle stats from the library, a shared link, hints and the result screen. Posted a long comment, revealed and hid spoilers, loaded older replies and checked deletion, cancellation, guest sign-in and withdrawal. Checked private links, publication warnings, personal stats and the release notice. Repeated the guest walkthrough with guest moves included in the counts.
- Both features passed all 68 emulated Chromium and WebKit configurations above, including the Duo sizes, short landscape, fold and safe-area overrides and mixed input. Rotated the comment draft in ordinary windows. Also checked puzzle dialogs in Traditional Chinese, French and German at 320×568, 568×320, 390×844 and 1440×900. Payment walkthroughs used English. Physical devices, native keyboards and screen readers remain untested.
- All 2,945 tests in the shared checkout passed with six workers, including [guest conversion and expiry](tests/server/puzzles.test.ts) and [discussion access across servers](tests/server/puzzleSocial.test.ts). Checked 54 bundled solutions and 72 local saves. No saves were blocked. Verified the build, release history and all 12 language packs.

- In the follow-up, opened and dismissed the four board tooltips by touch, mouse and keyboard in all 68 layouts. Checked the guest library notice and public stats through expiry. Fixed overlap during a tap on short screens and kept the notice out of the hinge. Repeated tooltip checks in all 12 translations on three Chromium layouts.
- Rehearsed the stats migration from revisions 16 and 17 with a restricted writer connected. Totals survived deletion, duplicate attempts and a rolled-back move. [Migration tests](tests/server/initialize.test.ts) cover adopting a standalone database. All 2,946 tests, 54 puzzle solutions, 72 local save checks and all 12 language packs passed. Rebuilt after a concurrent translation edit interrupted a rules check.

## Hosted cards in puzzle intel and opponent replies · December 12, 2026

- Both solver seats passed all 68 emulated Chromium and WebKit profiles above. Checked clues on duplicate and nested hosts, selective name disclosure, counter balances, slot ranges and matching any host. Recorded conditional replies, exported and imported the puzzle JSON and replayed both winning branches. Repeated the walkthroughs on six profiles after sharing the board position and counter code.
- Repaired stale host names and child slots in both browsers on desktop, portrait and short landscape phones. Spot-checked German, French and Traditional Chinese on phones. Physical devices, native pickers and screen readers remain untested.
- Checked a hosted card on each of the 140 eligible hosts and all 13 trojans. Verified installed and stored cards, including their different counter rules. Restored a saved encounter with duplicate hosts and duplicate programs, replayed a break and checked which copy spent the counter. Moving a program to another ice changed the recorded Corp reply without disclosing the unrezzed ice.
- All 2,908 tests passed with six concurrent workers after an account test hit a connection reset on the first run. Checked all 54 bundled puzzles and all 72 local saves, including eligible rewinds, with none blocked. The build, release history and all 12 language packs passed.

## Install checkboxes and Arissana · December 12, 2026

Across all 68 emulated layouts above, opened Arissana’s picker for one free program. Checked the run-end warning, checkbox help, both Inspect actions, the checked Review action, confirmation and run-end trash. Checked A Teia’s optional ice and root installs, required replacement, board and picker Inspect, quick menu, cancellation, privacy and rewind. Verified Brân’s placement just inside the encountered ice and the changing placement preview when marking Brân for trash.

Also exercised checkbox and Inspect on single inline offers for both seats across the same layouts, resizing within each browser and input mode. Rechecked Magdalene’s mixed and single-card offers, the program shortcut tip, Timing, drag replacement, Corp Add and mandatory ice trash at 320×568, 568×320, 390×844 and 1440×900. The English Corp checkbox and its tooltip button fit beside the destination in one 44px row at 390×844.

Both checkbox tooltips passed in all 12 translations at 320×568 and 568×320 in Chromium and WebKit. Reduced the shortcut tip’s padding and line spacing at widths up to 350px to keep both buttons visible, including in Japanese, German and French. The final translated Runner checks used the actual fonts and text without translated card images. Retried cases interrupted by a local rebuild, server startup or an account request during reload. Physical devices and screen readers remain untested. The build, language checks, release history, 54 bundled puzzles and a read-only preflight of 72 local saves passed. Older edited puzzle lines can still replay the automatic free install.

## Puzzle solution move log · December 12, 2026

Played both sides and compared four lines with different verification states in Chromium and WebKit across all 68 layouts above. This included all ten iPhone Duo sizes, both hinge orientations, short landscape, safe areas and mixed input. Two Chromium and three WebKit seat walkthroughs passed on retry after timeouts.

- Recorded a Corp rez and a conditional pass. Compared the same ice approach across openings one click apart, rotated while inspecting a reply, switched between log and comparison and branched before a solver move. Verified, downloaded and published the two wins by private link on disposable accounts.
- Changed and restored a Runner reply, branched twice within the Runner turn and navigated the shared opening. Checked the first line’s moves and replies, switching pairs, removal and restoration. Branching before the last solver move kept the original. An exact duplicate could not publish.
- Checked all 12 languages at 320×568 and 568×320 in both browsers. Long conditions use two lines in the log. Imported a two-line puzzle, inspected both seats and canceled a branch without changing the saved draft.

The build, release history, language checks, 54 official puzzles and 51 puzzle server tests passed. Physical devices and screen readers remain untested.

## Inspect in program install pickers · December 12, 2026

The [picker walkthrough](tests/audit/programInstalls.mjs) and additional browser checks passed all 68 layouts above. Checked the spotlight on an eligible ⓘ, the Field guide, closing Inspect without making a move, direct taps, both install actions across successive turns and rotation. Checked a single inline Pantograph offer across the same layouts. The tip, Inspect and confirmation also passed in all 12 translations at 320×568 and 568×320 in both browsers.

At 320×568, 568×320, 390×844 and 1440×900 in both browsers, checked Arissana’s paid grip choice and run-end trash, and Magdalene’s choice of discarded hardware or a program. Also exercised Decline, full memory, Always and a hardware-only offer. In the engine, Arissana’s lone free install skipped the picker and honored both the one-install memory request and Always. At 390×844 and 1440×900, searching the stack with Self-modifying Code preserved the filter and installed the offered copy from a grouped row.

Rechecked direct play, the card menu and dragging to replace at 320×568, 568×320 and 1440×900. WebKit used a mouse for dragging. The build, release history and language checks passed. These were emulated layouts. Physical devices and screen readers remain untested.

## Hosted cards in puzzle setup · December 12, 2026

- Validated and previewed one attachment for each of the 140 eligible hosts and each of the 13 trojans. Checked installed programs, held cards of either side, memory, Hush, facedown copies, limits and recorded wins. Replaying a break spent a counter from the selected Botulus on the selected ice. The Runner could see its program without seeing the unrezzed host’s identity.
- Both seats passed all 68 Chromium and WebKit configurations above, including the short landscape phones, every Duo layout, folds and mixed input. With disposable accounts, set up duplicate hosts, moved, reordered and removed attachments, changed counters and checked the no-ice prompt. Recorded wins, stepped back and forward, downloaded JSON and imported new drafts. Checked nested Matryoshka copies on Muse, a card held on Bling and a Corp card held on Détente.
- Rechecked both browsers at 568×320, 390×844 and 1440×900 after changes to setup and card limits. Read-Write Share stopped at four cards, hid their identities from the Corp and let the author move a held trojan onto unrezzed ice. All 2,904 tests, release history and 12 language packs passed.
- Traditional Chinese passed in both browsers at 320×568, 568×320 and 390×844. Physical devices and screen readers were not tested.

## Puzzle editor controls · December 12, 2026

Walked through both seats in Chromium and WebKit with disposable accounts across all 68 configurations above, including both hinge orientations, all iPhone Duo sizes and short landscape phones.

- Recorded a Corp rez, viewed the board, then branched to leave the ice unrezzed with Cleaver installed and at least six credits. Rotated with the condition open. Verified both wins, downloaded JSON, started another line after a solver move, switched lines, removed the extra one and published by private link.
- Searched 11 legal Runner moves, cleared an empty result, chose a draw, delegated to Architect and restored removed replies and lines. Checked the card, counter and player stat controls, comparisons, slot ranges, nested groups and saved conditions.
- Changed and restored setup, intel and zone choices. Checked open Chromium menus against the hinge and safe areas. WebKit exercised the styled field and selected values without inspecting the OS picker.

The build, release history, 12 language packs, all 54 official puzzles and the 12 opponent decision and draft tests passed. The browser checks used English and emulated devices. Physical devices and screen readers remain untested.

## Lightweight daily sign-in renewal · December 12, 2026

Repeated the sign-in walkthrough below in all 68 configurations. Daily renewal returned only the display name and account ID. Page loads and background profile sync still returned saved data. All 50 account, hosting and migration tests passed, along with the build, release history and language checks. Elapsed time and tab visibility were simulated. Physical devices and real tab suspension remain untested.

With a synthetic 256 KiB profile, the full response body was 262,293 bytes and the renewal response was 96 bytes. In a separate disposable PostgreSQL schema, both a due renewal and a same-day recheck succeeded when selecting the profile field would raise an error.

## Automatic sign-in renewal · December 11, 2026

All 68 Chromium and WebKit configurations passed with disposable accounts. Opened Player profile by touch or mouse and dismissed it by keyboard. A visit, a return to the tab and input the next day renewed the existing browser cookie and database session. Same-day input, profile sync from another device, synthetic input and a hidden reload left expiry unchanged. The walkthrough simulated elapsed time and tab visibility. Physical devices and real tab suspension remain untested.

All 50 account, hosting and migration tests passed, including [concurrent renewal and idle expiry](tests/server/auth.test.ts) and [gateway expiry and the five-minute sign-in check](tests/server/accountAccess.test.ts). Also checked the build, release history and all 12 language packs.

## Recording opponent replies · December 11, 2026

Played through both seats in the editor on disposable accounts. Each of these walkthroughs passed all 68 configurations above.

- As Runner, recorded the Corp rezzing Maskirovka, then branched at the approach and left it unrezzed with Cleaver installed and at least six credits. Checked the nonmatching opening, repeat toggle, nested counter group, card picker, rotation, board view and both wins. Started a third line after gaining a credit, verified it, removed it and published the two remaining lines by private link.
- As Corp, took the Runner seat on the intervening turn, picked a credit on the board and delegated one choice and then the rest to Architect. Branched to a draw, tested All and Any, scored on both paths and restored removed replies and lines. Checked the summary, condition state and control positions in both seats.
- Downloaded and reimported a complete Runner puzzle and an unfinished Corp draft. Checked reload, preserved seeds and choices, new private IDs and invalid files. Resumed an incomplete sibling from a verified line, changed a slot range and checked the saved rule.

The [live and replay checks](tests/server/puzzleDecisions.test.ts) cover conditional rezzes after rewind, playback for the chosen line, shared prefixes, repeated approaches, illegal choices, Architect delegation and legacy action plans. The [draft checks](tests/server/puzzleDrafts.test.ts) cover independent copies and private listings. All 431 server tests, 54 official puzzles, 12 language packs, release history and the build passed. The browser walkthroughs used English and emulated devices. Physical devices, screen readers and individual card interactions outside these fixtures remain untested.

## Puzzle copies and free rezzes · December 11, 2026

The [puzzle editor checks](tests/server/puzzleAuthorPlay.test.ts) cover both copies in a private search, a reordered menu, a different puzzle seed, a complete R&D order and rejection of a repeated pick. In the actual editor, resumed at the affected decision on both sides. Ob installed and rezzed Mavirus from a grouped pair. Cataloguer ordered four cards including two identical prints. Both walkthroughs reached a win and saved the expected moves across all 68 configurations. A separate audit found no ambiguous choices in 20,399 decisions from 80 simulated games.

Replayed a steal of Send a Message through the next Archives run. Only the free rez entry changed. Opened and dismissed both card previews from Match log and, where visible, the recent log across all 68 configurations. Checked the score and steal paths, declining the rez and an unrelated free rez. The historical replay checks compare the full restored board and remove the verified source label only when comparing with release 183.

Both walkthroughs used English browser emulation. Physical devices and screen readers remain untested. All 2,879 tests and 54 puzzles passed. All 70 local saves remained playable. Checked translations, release history, the build and the served assets on port 4310.

## Match menu checkboxes · December 11, 2026

In Traditional Chinese at 354×604, the long manual payment label squeezed its checkbox to about 5 px wide. After the fix, every checkbox stayed 20×20 px in both browsers at that size and across all 68 configurations above.

On both multiplayer seats, toggled one-click actions, grouping, stacking and manual payments. Checked the two spectator options where the compact menu appears and the tips option in the opening lesson. Tested the boxes and labels, keyboard and mixed input, scrolling, closing and reopening, and rotation without display overrides. The Runner menu also fit in English and all 12 translations at 320×568 and 568×320. Physical devices, screen readers and the older saved-game timing checkbox remain untested.

## Timing tooltips · December 11, 2026

Both seats passed all 68 emulated layouts above. Opened each explanation by pointer or touch and by keyboard, including when focus scrolled a row into view. Checked Escape, outside dismissal, scrolling, rotation and the collapsed guide. Reading help left the settings unchanged. Changed the selectors, enabled **Stop at all windows** and read help with the selectors disabled. Checked that a fresh login inherited the saved settings for that side and that existing games and the opponent kept theirs.

Both browsers checked all 12 translations on both sides at 320×568 and 568×320. The tooltips fit without scrolling or covering their labels. The [Runner puzzle walkthrough](tests/audit/puzzlePauses.mjs) passed on all 68 layouts. Checked Corp recording and match-only help for guests, lessons and puzzles in both browsers at 320×568, 568×320 and 1440×900. Physical devices and screen readers remain untested.

## Account timing and memory help · December 11, 2026

Both seats passed all 68 responsive configurations above. Changed **Run begins** and **Stop at all windows** from a multiplayer table, opened a new game in a separate login and browser context and reset the defaults to Smart. Checked that the other seat’s choices stayed private, the original match kept its settings and the next match picked up the reset. At 320×568, 568×320 and 1440×900 in both browsers, a guest, a puzzle solver and a player in lesson free play saw match-only settings and their changes stayed in that game.

The [program walkthrough](tests/audit/programInstalls.mjs) checked the meter’s help on demand, the one-install toggle, Smart and Always, the unchanged size of the meter, drag-to-replace and the picker shortcut. A first pass found the drag tip could appear when a card scrolled into view just before the test sent a keystroke or began dragging. The walkthrough now uses the one-install toggle before testing those gestures. The dedicated picker case still starts with an unseen tip. All three scenarios passed on all 68 layouts after rerunning the two gesture scenarios.

Both browsers checked all 12 translations at 320×568 and 568×320 for both seats. Checked the account label, timing explanation, manual override and MU tooltip. Repeated the Japanese portrait check after waiting for the language pack to load. Touch holds, safe areas, mixed input and folds were emulated. Physical devices and screen readers remain untested.

The [account](tests/server/auth.test.ts), [multiplayer](tests/server/deploymentSafety.test.ts) and [solo](tests/server/networkSolo.test.ts) checks cover concurrent changes, older profile saves, off-turn updates, restarts and rematches. All 2,877 tests and 54 puzzles passed. All 70 local saves remained playable. Also checked types, translations, release history, the production build and the served assets on port 4310.

## Optional shortcuts and program install timing · December 11, 2026

The [program](tests/audit/programInstalls.mjs) and [shortcut](tests/audit/shortcutTips.mjs) walkthroughs exercised the 68 configurations above. Checked the highlighted cards, MU meter and picker checkbox, rotation, opening the relevant Field guide entry, and dismissal. Clicking a highlighted card or pressing a game shortcut while a tip was open spent no clicks. Two different tips appeared during the same decision. Dismissing the keyboard preview removed its temporary key labels. Reloading preserved the tip history. The opening lesson and a separate free-play check in the breakers lesson showed no tips.

Checked the one-install request, the unchanged size of the meter and board, drag replacement and cancellation, right-click actions, double right-click Inspect, ordinary taps and drops, and optional and required trash selections. Switched from Smart to Always via the MU meter, reloaded, kept every program with spare memory and switched back. The [install tests](tests/engine/programInstall.test.ts) cover automatic installs, a protected host, the empty rig, an open decision and privacy. The [profile tests](tests/server/auth.test.ts) exercise concurrent devices and existing profiles with the retired match limit.

A separate board-gesture walkthrough covered all 68 configurations in Chromium and WebKit. It checked the jump buttons where available, dragging a run card and positioning the pop-up clear of its highlighted targets. Also checked installed run abilities at 320×568, 568×320 and 1280×600 in both engines. In a repeat of the program tip walkthrough, the test server failed to start once at 385×571. Three isolated retries passed.

Chromium checked all five pop-ups in the 12 translations at 320×568 and 568×320, including both install contexts, the optional shortcut label, the Field guide and changing program timing. Also checked the Polish Timing selector in both browsers across the 66 viewport and display configurations.

All 2,875 application tests and 54 puzzles passed. No saved game was blocked. Also checked types, translations, release history and the built game on port 4310. Phones, safe areas, mixed input and folds were emulated. Physical devices and screen readers remain untested.

## One-time shortcut tips · December 11, 2026

The [shortcut walkthrough](tests/audit/shortcutTips.mjs) passed all 68 configurations above. Checked no tips in the first lesson, touch and mouse inspection, the return to the board, the per-match limit after reload, shortcut labels disabled or bound to J, and the guide opening on the relevant tip. In both browsers at 568×320 and 1440×900, free play in the breakers lesson allowed optional program trashing and recorded no tips. Profile tests covered competing claims from two devices, learning without spending the match allowance, older saves and guest signup.

A separate gesture walkthrough passed all 68 configurations. Checked manual scrolling both ways and suppression after automatic scrolling, and compared dragging a run card with picking its server separately. On 31 layouts the jump buttons appeared in both directions. Also checked installed run abilities and the Corp hand shortcut. Chromium used touch gestures at 320×568, 568×320 and 594×406. Mobile WebKit used simulated touch events with real scrolling. Both engines checked all 12 translations at 320×568 and 568×320 by changing languages after triggering each tip. Checked both jump labels, guide search for all five tips, and the absence of a game-click definition on right-click.

Arrow-key navigation triggered the keyboard tip in both engines. In separate checks at 320×568, 568×320 and 1440×900, Tab moved between action buttons in Chromium. With this Mac’s WebKit settings it moved focus off the table, leaving the tip hidden.

The program install walkthrough passed all layouts, including a retry at 951×585 with a vertical fold. The check now waits for the Corp advance to complete before opening the next card menu. All 2,872 tests passed. Verified the build, release history, language checks and served files on port 4310. Physical devices, screen readers and independent translation review remain untested.

## Drag to replace a program · December 11, 2026

Both [program install walkthroughs](tests/audit/programInstalls.mjs) passed all 68 configurations above. Checked canceling before release, changing targets, dropping on a card edge for an ordinary install, reloading the preselected review, changing the trash selection and confirming. The earlier tap, picker, memory and Inspect paths still passed. Chromium used touch drags on phones, tablets and both mixed-input profiles. WebKit used mouse drags and touch taps on the mobile layouts.

At 320×568, 568×320 and 1280×600 in both engines, checked targeting an exposed copy in a stack of three, scrolling a crowded rig, and moving to an ice or rig host. The caption stayed above the target where space allowed. Chromium also passed the tip, guide and replacement flow in all 12 translations at 320×568 and 568×320.

All 2,872 tests passed, including restoration during host choice. Verified all 54 puzzles and 70 local saved matches. The build, release history and language checks passed. Verified the served shell, bundles, manifest and all 12 language packs on port 4310. Physical devices, WebKit touch drags, screen readers and independent translation review remain untested.

## Program installation and card menus · December 11, 2026

The [two-seat walkthrough](tests/audit/programInstalls.mjs) passed all 68 configurations above. It covers optional and required trashing, extra selections, keeping everything, returning to the board, ordinary tap and mouse drag, and Madani with and without a picker. The MU meter, stats row and board kept their dimensions through arming, canceling and rearming. Checked the first tip, guide search and reload, Corp advance and server selection, the ambush warning, keyboard navigation, Shift-click and double right-click. A separate pass at 320×568, 568×320 and 1440×900 in both engines and both mixed-input profiles checked the Inspect header, outside dismissal, inactive cards and closing the menu when the position changes.

When the first tip appeared in a picker on short landscape phones, its dismiss button could scroll under the picker’s close button. After shortening that tip and moving the checkbox above it, all 68 configurations passed a second walkthrough. Both close buttons stayed separate, and players could search the guide, dismiss the tip and finish the install. Chromium also passed both the board and picker flows in all 12 translations at 320×568 and 568×320. Longer translations may require scrolling in landscape.

Run the walkthrough from `game/` with the browser settings above.

```sh
./with-bun ./postgres run node --experimental-strip-types --test tests/audit/programInstalls.mjs
```

All 2,870 tests passed with four workers after one guest registration request hit a broken pipe in the first run. All 54 puzzles verified. All 70 local saved matches restored, 53 with at least one menu refreshed. The build, release history and language checks passed. Verified the shell, bundles, manifest and 12 language packs on port 4310. Physical devices, screen readers and independent translation review remain untested.

## Run shortcut destinations · December 11, 2026

Both seats passed all 68 Chromium and WebKit configurations above, including the short landscape phones and every Duo layout. Checked the next rezzed ice, unrezzed ice, the final approach to R&D and the Corp’s rez price. Used the regular actions, both shortcuts and Jack out. Opened and dismissed movement help, rotated touch screens and checked desktop keyboard shortcuts, accessible descriptions and control bounds. Repeated the four shortcut states in all 12 translations at 320×568 and 568×320 with Diviner and a longer ice name.

The full matrix used the table with isolated match views and applied each submitted command to the engine. A fresh rez returned priority to the Runner. The first fixture omitted the screen’s safe-area padding. The rerun included the screen and navigation space. Also checked private choices, interruptions and the final pass to R&D in live games at 390×844, 568×320 and 1440×900 in both browsers. Physical devices, screen readers and independent translation review remain untested.

All 61 targeted engine, server and UI tests passed, including a check that a view of both hands still hides the next ice’s name when it’s unrezzed. Verified the build, language packs, release history and served JavaScript and CSS on port 4310.

### Distinguishing passed ice from the next encounter

Repeated all 68 layouts with both a short and a long pair of ice names. Checked the passed ice heading, the generic heading for hidden ice and the next ice heading when a manual stop removes the shortcut. Both seats kept their normal controls and help. Tested all 13 languages in Chromium and WebKit at 320×568 and 568×320 with both title pairs, Archives and Server 12. Waited for the language change before comparing captions, since the two Chinese scripts can share a caption. Checked that card references use their localized titles and that numbered and central servers use their localized names.

Repeated the six live R&D walkthroughs above and played twelve two-ice runs in the same layouts. Confirmed the Runner reached the rezzed ice or regained priority after a fresh rez. The latter check submitted the Corp rez through the test client. Physical devices, screen readers and independent translation review remain untested.

The revised privacy test covers a displaced card and derezzing either ice. All 85 targeted tests passed, including the language and replay suites. Verified the rebuilt bundles and all 12 served language packs on port 4310.

## Strength, finale objectives and Undo · December 11, 2026

Restored the two reported Heist positions. Scatter Field had 7 strength on R&D and 3 on HQ. Only the R&D copy received its own +4 bonus. Both received the +3 finale modifier. In the other game, the Runner could undo starting the run until the Corp responded. The Runner's help explains the boundary without identifying the response or the Corp's timing settings.

- Walked through the built Heist, multiplayer and Skirmish UI on all 68 configurations above, rotating English and all 12 translations. Inspected strength during an encounter, expanded the player panels, opened the resolving pile and the finale briefing, and checked both modifiers while scrolling. Checked immediate Undo, the history arrow, Rewind, locked decisions, solo confirmation, multiplayer requests and keyboard shortcuts.
- Repeated the Heist walkthrough in every language at 320×568 and 1440×900. Repeated the multiplayer and Skirmish language checks at those sizes and 568×320. Long toolbar captions can yield to icons. Hover, keyboard focus or a hold still shows the full label.
- Checked the bounds of the two open tooltips in all 13 languages at all 29 ordinary sizes in both browsers. Neither covered the objective or its own control. Kept the tooltip open through an opponent response on desktop and three phones to check that it moved as its text grew.
- Opened compact and full card details for ice, a boosted breaker and a negative total from an older recording across the 68 layouts. Checked rotation, touch dismissal, keyboard focus, Escape and returning to the mouse. Rechecked desktop and mixed inputs after fixing a tooltip that dismissed itself when the mouse was in the corner. A stacked-fold load and a 594×368 tap to dismiss timed out under load and passed on retry.

The browser checks used isolated snapshots and captured commands. The server tests exercised real decisions, private responses, restart and rewind. WebKit holds used simulated pointer events. Physical devices, screen readers and independent translation review remain untested.

All 2,863 tests passed across the full run and a rerun of the 416 server tests. The historical comparison now omits only the new strength labels and amounts when checking the original board hashes. It still compares the full board on every restore. A telemetry timeout passed at lower concurrency. Verified all 54 puzzles, the build, language packs, release history and the local server on port 4310.

## Reading the live match log across turns · December 11, 2026

Reproduced the turn-change jump at 1280×720. The first private draw moved from 29 pixels below the top of the log to 100 pixels above it. With the fix, the same draw stayed 29 pixels below the top in Chromium and WebKit, including rapid discards.

The live table and replay controls passed all 68 layouts above. In the 23 with a visible log, an expanded draw stayed within one CSS pixel of its starting position through 11 updates, multiple turns and more than 12 newer lines. Both stacked folds needed larger text to make the sample scrollable. Checked the update count, opening the full log, rotation on ordinary touch layouts and returning to live play by scrolling or selecting the down arrow. A 12-pixel scroll still followed play. The 45 layouts with a hidden list passed the full log and receipt checks.

Checked both header labels at every width from 245 to 270 pixels in English and all 12 translations. Synthetic updates covered receipt expansion, late history, silent decisions, repeated actions, resizing, temporarily hiding the list and changing seats. Physical devices and screen readers were not tested.

## Live match log tint · December 11, 2026

Live matches and replay navigation passed all 68 emulated layouts above. Took two credits, drew twice, opened both compact and full log layouts, inspected a draw receipt, rotated ordinary touch windows and returned to play. Checked the opponent’s free draw and repeated paid draws. Visible new rows and repeat counts changed background for 550 ms. Hidden logs, reloads, history, reduced motion and replay seeks stayed quiet.

At 1280×720 in both engines, checked rapid Corp repeats, updates behind the open dialog, the saved motion preference and switching on reduced motion during a tint. In Chromium, a turn change can still return a scrolled log to the bottom. Verified that this update stays quiet. Synthetic live steps in both engines also covered grouped results, notes added to an earlier play, standalone receipts, history arriving late and the rolling 12-line window. The count in that window can stay at ×12 on further repeats. Physical devices were not tested.

## Punctuation around linked words · December 11, 2026

Reproduced commas starting a line in English and Russian and an opening quote left behind in Japanese. Scanned 396 lesson and coaching messages in English and all 12 translations with representative card and server links. In Chromium and WebKit, compared adjacent character positions at 18 text widths from 145 to 400 pixels. No detached punctuation or horizontal overflow in 185,328 samples. Both Cleaver draw prompts also passed at every integer width from 130 to 400 pixels, including a Japanese full stop that previously extended past the panel in Chromium.

All 68 layouts above passed the table and deck walkthroughs. In guided and Free play, opened and dismissed definitions, inspected Cleaver, highlighted board references, asked for a hint, drew and installed. Rotated with a definition open. In a deck guide, opened two long card names and checked their accessible labels, printed rules and return path. Punctuation stayed against the last word of a two-line Polish title. Used emulated touch, pointer and keyboard with lesson snapshots and a temporary deck.

At an artificial width of 130 pixels with 17-pixel type, some longer words elsewhere in the course still forced a break before punctuation. The narrowest measured lesson text was 8.65 em, above that stress case of 7.65 em. Physical devices, screen readers and individual puzzle pages were not tested.

## Answer alignment · December 11, 2026

On all 68 emulated setups, each line of the bypass answers was within 2 CSS pixels of center. Checked one and two copies, all three choices at Threat 4, inspection, rotation, hover, keyboard and touch. Verified spending, removing, declining and skipping in disposable matches at 390×844, 568×320 and 1440×900 in both browsers.

Checked early answers, effect progress, warnings, prevention and inline credit symbols. Compared plain answers with menus where only one choice has a separate detail, and with competing card actions. Checked alignment and submitted commands across the same layouts. Repeated representative prompts in all 12 translations at 320×568 and 568×320 in both browsers. These checks used engine positions and captured commands. Rapid consecutive taps sometimes needed a half-second pause. Physical devices and screen readers remain untested.

## Card art in decision headers · December 11, 2026

The [source header](CHOICE_AUDIT.md#identifying-the-card-behind-a-prompt--december-11-2026) passed on all 68 emulated setups above. Checked opening the full card and returning without answering, rotation, hover, keyboard and touch.

- Both bypass answers worked with one source and with two copies. Repeated the counter and skip checks in disposable matches at 390×844, 568×320 and 1440×900 in both browsers. Sampled all 12 translations.
- Checked single and successive effects, progress, incoming damage and prevention from both seats. Repeated these in every translation at 320×568 and 568×320. Checked both numbered traces, changing the bid, matching or accepting the trace, and a sealed psi bid and reveal. On narrow screens the trace label can wrap below the card. Tested all 12 translated bid labels with English card names.
- In live early choices, inspected the card and the separate timing help, queued an answer, interrupted it and answered again. Checked the identity header separately. Three Chromium tablet layouts needed a half-second pause between taps to complete payment. Paced retries cleared a connection limit on the test server.

The effect, prevention and bid checks used engine positions and captured commands. Physical devices and screen readers remain untested.

## Card ability costs and optional effects · December 11, 2026

Compared the printed rules and engine offers for both seats. The audit covered all 138 cards with registered activated abilities, breaker controls, Expend or a discard action, plus three access tools. Added examples from choice prompts and all nine registered sets of printed modes. Across 194 cards, checked 559 distinct offers in English and all 12 translations, including amounts, symbols, who chooses and which steps can be declined. Game states and choice prompts were sampled. Short captions for targets and basic commands still rely on the surrounding question.

Exercised card menus, identities, HQ, Archives, scored agendas, encounters and choices at all 68 emulated setups above. Checked dispatch against the engine's offered keys, with separate payment and resolution checks. Repeated representative menus in all 12 translations on short portrait and landscape phones. Checked inspection, Back, rotation, Quick Play and accessible labels. Reran overlapping hand taps with the card exposed and rapid taps with extra time between gestures. Long panels can require scrolling, including the jack-out note on Project Yagi-Uda at 320×568. Physical devices, screen readers and independent translation review remain untested.

The [payment checks](tests/ui/cardMenu.test.ts) exercise both Basalt Spire costs and recovery of the trashed card, and declining Roughneck's optional removal after paying three clicks. All 2,858 tests and 54 puzzle solutions passed. The build, language and release history checks passed. Verified the rebuilt page, scripts, styles and manifest on port 4310.

## Learn to play · December 11, 2026

Walked through the scripted parts of all nine lessons with motion enabled across all 68 emulated layouts above. The browser walkthrough used the real table, lesson deals and server snapshots. It included 8,160 moves, 1,292 hints, alternate choices, wrong-card feedback and the handoffs to independent play. Each translation ran in portrait and landscape in both browsers. The engine finished the independent parts of lessons 5, 8 and 9 with hints at all three difficulties.

- In **Get past a barrier**, drew and installed Cleaver, broke the first barrier, then tried running Archives immediately, earning credits first, letting the ice stop the run and retrying on the last click. Checked the free-play advice and hints. Repeated the lesson at 320×568 and 568×320 in all 12 translations. The browser walkthrough restored earlier snapshots. A separate server test checked rewind across repeated moves.
- At default speed, sampled movement and checked cleanup of draws, installs, card flips, scoring, trashing, counters and damage across the course in Chromium at 1440×900 and WebKit at 594×368. Reduced motion suppressed board effects in Chromium at 390×844.
- Checked all 590 tutorial messages in each translation, including card names, numbers, placeholders, visible and spoken action labels, hints and links for 35 introductory terms. Opened and dismissed definitions on the board. Rotated with the Cleaver reading or a hint open, then played the next move.
- After fixing an overlap with longer translations, toggled Hint at all 14 practice decisions across the 68 layouts and in every translation at 568×320. All header buttons stayed reachable. Touch, mouse and keyboard toggles worked, and rotation preserved the active hint.

Rapid taps sometimes opened a definition or card preview while controls were moving. Sixteen layouts passed on retry with settled targets. In one Chromium run at 1440×900, the moving hand covered Offworld Office in lesson 2 for 4.8 seconds. This did not recur in 12 targeted repeats. Physical devices, frame rates, screen readers and native-speaker review remain untested.

## Table and Field Guide help · December 11, 2026

Two English walkthroughs passed all 68 configurations above. Checked the first lesson, glossary search, both seats and the action dock. Spent clicks, ran HQ, inspected cards and opened the piles and shortcut settings. Checked the score help with two agendas per side, memory, the stack and run credits. Verified tooltip text, accessible descriptions, fit, dismissal and rotation. All 11 revised messages resolved in each of the 12 translations.

Three WebKit lesson loads (594×406, 669×867 and 669×902) exceeded the initial 4.5-second wait and passed with an 18-second wait. WebKit long presses used simulated pointer events. Physical devices and screen readers were not tested.

## Adaptive click clocks · December 11, 2026

Four live walkthroughs each passed all 68 configurations above, including both browsers, all ten iPhone Duo sizes, short landscape, folds, safe areas and mixed input.

- Played both seats, spent to zero and refilled each turn. Checked the visible clocks or number in the player panel and action dock, including bonus clicks and a 12-click puzzle. Opened and dismissed help, expanded the panels and rotated ordinary touch layouts. Spend and refill animations started on the visible indicators. Reduced motion suppressed the bonus-click animation.
- Opened the first lesson’s click definition, both examples in the field guide and the Conduit reading. Ran HQ and checked the change from four clicks to three. Verified clock prices and payments on installed cards, a two-click run, an identity ability and Purge, including its disabled state.
- After allowing the numeric display to stack in unusually tight panels, checked four, six and twelve clicks with ordinary and crowded balances at all 29 window sizes in both browsers. In the 320-pixel fixture with 88 credits, 12 run credits and 12 cards against a limit of 10, the single clock retained its 14-pixel size.

The live sessions used English and muted audio. Checked translations and accessible symbol labels separately. Physical devices, screen readers and animation timing frame by frame were not tested.

## Shared payment and effect rules · December 11, 2026

Compared 4,648 positions with commit `268e8226`. The 30,097 move records and ordered choice IDs matched, including cases with different captions. Ten saved positions with affected offers reopened with fresh action keys and the same puzzle choices. The [route audit](tests/audit/interactionRoutes.mjs) found no missing actions in 35,941 offers. The [Working Prototype check](tests/ui/cardMenu.test.ts) compared the full command and menu with actual payments, credit gains and the resource's destination for an empty rig, a facedown card and an eligible resource.

Checked 17 board and choice menus on all 68 emulated setups, including the ten iPhone Duo sizes, short landscape, hinges, safe areas and both mixed input profiles. Repeated the menus in all 12 translations at 320×568 and 568×320 in Chromium and WebKit. Each run checked 37 selections against the offered keys. Walkthroughs covered inspection, Back, rotation, scrolling and visible and spoken labels. Shortened Moon Pool's Japanese description after it exceeded the available height. Verified that early choices on Wall to Wall retain the empty R&D warning in the tooltip and accessible description. Long descriptions on The Artist need scrolling on the smallest phones. The harness used game positions and captured commands. Physical devices, screen readers and independent translation review remain untested.

All 2,853 game tests passed after switching a replay timing test from its English caption to the ability mode. The build, release history, schema and language checks passed. The six live two-player approach, competing target and turn checks passed with both primary input types. Port 4310 served the rebuilt page, manifest, JavaScript and CSS.

## Costs and effects from game offers · December 11, 2026

Compared 42,031 projected decisions with commit `a1ca1cbd`. In 999 qualifying menus the same 2,674 commands appeared in the same order. All 872 inspected card actions and 20 competing targets or abilities used rule descriptions, board prices or target information. Of 14 compound choice captions in the sample, 12 now separate the additional effect or condition. Predictive Planogram keeps both sequences intact. Short options such as choosing a zone, taking damage or ending the run can use the original localized command.

The comparison covered rule, UI, story and puzzle tests, recovery cases, 475 recorded decisions, 13 installed-card examples and 159 seeded games. No missing routes, empty or duplicate options, or unfilled slots in visible or spoken labels in English and the 12 translations. One additional seed (140) was excluded because the previous build attributed a credit receipt to the other face of a flipped identity on restore. This sample does not cover every game state.

Walked through 18 board menus and eight additional positions on all 68 emulated setups. Checked 58 command selections per setup, card inspection, Back, rotation, reachability and wrapping. The browser harness rendered engine positions and captured the selected keys. Repeated the first set in all 12 translations at 320×568 and 568×320 in Chromium and WebKit, plus German and Traditional Chinese at 390×844. The Spanish landscape walkthrough passed on retry after a tap opened a preview. Rechecked Charlotte Caçador's advancement cost across the matrix. The other eight positions passed in German and Traditional Chinese in both phone orientations and browsers. Physical devices, screen readers and independent translation review remain untested.

The [hosted install check](tests/ui/cardMenu.test.ts) changes a command's wording, removes the quote and mutates a projected copy. Confirmed prices depend only on the offer and each seat sees its own actions. The build, release history, schema and language checks and all 2,852 tests passed. Repeated the full suite with five workers after a test process loaded two different revisions of the offer helper during editing. Six two-seat walkthroughs of approach, turn and competing target choices passed in both mixed-input profiles. Restarted port 4310 and verified the page, manifest and browser assets against the build.

## Card actions and single-effect questions · December 11, 2026

The shared board rendered 10 Corp and Runner menus from game positions on all 68 emulated setups above. All 22 commands sent the expected key. Checked full-card inspection, Back, focus return, rotation, scrolling, optional and required choices, effect warnings and the shared priority target. Also opened Paule’s Café’s hosted cards, inspected Cleaver and installed it from the tray. Both mixed-input profiles passed after spacing out fixture changes. Chromium treated some rapid taps across successive examples as double taps, which the menu ignores.

Repeated all ten menus in all 12 translations at 320×568 and 568×320 in Chromium and WebKit. Also checked German and Traditional Chinese at 390×844. Verified all 108 ability limit labels with spent and unused states for turns and runs. Repeated the five menus with click costs or gains across the 118 setups and checked 944 displayed amounts against their localized accessible names. Longer panels scroll on short screens. Physical devices, screen readers and native-speaker review remain untested.

The [menu checks](tests/ui/cardMenu.test.ts) cover single and variable hosted prices and selecting one versus several effects during Smart timing. The [route audit](tests/audit/interactionRoutes.mjs) checked 35,941 offers across 6,402 decisions, including identity abilities and passing via Timing. Two-player approach, turn and priority-target checks passed on both mixed-input profiles. All 2,852 game tests, language and schema checks, release history and build passed. The local server on port 4310 served the matching page, manifest, JavaScript and CSS.

## Public card targets and puzzle walkthroughs · December 11, 2026

The [two-seat board test](tests/audit/priorityTargets.mjs) exercised the shared target and paid ability on Spin Doctor. It checked the picker, both commands, full card inspection, rotation, a private answer, an interruption, recycling immediately and then trashing a different target. Repeated the interaction in all 12 translations at 320 × 568 and 568 × 320 in both browsers. The final menu shows the action, its gain or effect, and the source of the target choice. The original prompt and printed rules no longer repeat under the selected card.

Additional walkthroughs covered activating No Free Lunch before choosing a faceup hosted card, boosting an icebreaker through Inspect before hosting hardware on it, and finding and selecting a committed payment in the Cover Charge walkthrough. A temporary test server substituted an obsolete question ID to exercise the changed-options notice and reselection without an opposing play. All five walkthroughs passed on the 68 emulated setups above. The hosted-card, changed-options and puzzle checks ran before the final styling of competing card actions. Physical devices, screen readers and independent translation review remain untested.

[Public target checks](tests/engine/publicTargetQuestions.test.ts) cover both seats, duplicate facedown ice, optional, forced and destructive picks, interruption, recovery and the unchanged approach toll on Cayambe Grid. [Turn decisions](tests/engine/turnWindowChoices.test.ts) check unavailable declines and saved question identities. The engine now recognizes 46 questions on 45 cards. The build, release history, language and schema checks and all 2,850 game tests passed. [Puzzle tests](tests/server/puzzleSolution.test.ts) verify both commitment and redaction, and compare all 56 official lines under the previous timings. A read-only migration check confirmed the original starting positions and that the saved unfinished draft resumes at the same decision.

## Shared public questions · December 11, 2026

The two-seat walkthrough passed on all 68 emulated setups above, including every iPhone Duo layout and both mixed-input profiles. It covered the first and later Wall to Wall effects, choosing and changing a secret campus, using No Free Lunch before Alarm Clock, rezzing and keeping Mitra Aman, interrupting with the Runner’s identity, swapping the next ice, and moving The Holo Man at turn start. Repeated the walkthrough in all 12 translations at 320 × 568 and 568 × 320 in both browsers. Some long menus require vertical scrolling in landscape. The existing Traditional Chinese Mitra question includes the printed English name. The action buttons and header are translated.

Early taps on Mitra and rapid repeat clicks in the mixed-input checks initially timed out. The retries waited for the Corp to get priority and for the double-tap guard to expire. After reusing the existing save format for Wall to Wall, reloaded while waiting for the Runner and between modes at 568 × 320, 390 × 844 and 1440 × 900 in both browsers. The first reward resolved once and stayed unavailable on the next choice.

The [movement](tests/audit/movementChoice.mjs), [approach](tests/audit/approachChoices.mjs) and [turn](tests/audit/turnChoices.mjs) browser regressions also passed on all 68 setups. The browser walkthroughs sample the shared controls. Physical devices, screen readers and independent translation review remain untested.

[Turn questions](tests/engine/publicTurnQuestions.test.ts), [the shared move effect](tests/engine/turnWindowChoices.test.ts) and [approach choices](tests/engine/earlyChoice.test.ts) cover all 39 cards, ordinary timing, hidden information, interrupted decisions and restoration. [Migration checks](tests/server/puzzleSolution.test.ts) compare both players’ decisions and the final board. All 56 lines in the 54 official puzzles, all 546 decision schemas and all 2,838 game tests passed.

## Smart turn decisions · December 11, 2026

The [two-seat turn walkthrough](tests/audit/turnChoices.mjs) passed on all 68 emulated setups in Chromium and WebKit. It covers both seats’ interruptions, Bankhar’s server choice through rotation, a rez review on a highlighted destination, Isaac’s move and follow-up advancement, a boost before Underdome’s draw, discarding to hand size, Supercorridor’s bonus and keeping a pass before Clearinghouse resolves. Repeated the turn flow in all 12 translations at 320 × 568 and 568 × 320 in both browsers. Shortened the Bankhar prompt so Decline stays visible after an interruption on a short landscape phone.

Across all 68 setups, rechecked [movement](tests/audit/movementChoice.mjs) and [server approach](tests/audit/approachChoices.mjs). Separate walkthroughs changed the destination of Vovô and Adrian after an interruption, passed priority then removed a tag with Underdome, and recorded a winning two-turn puzzle by using Hype Machine to boost Clearinghouse from 5 to 6 damage. Four Chromium puzzle runs timed out before the first End turn. All four passed after waiting for the recorder before tapping Advance and allowing more time between steps.

Compared Smart with the previous timing on all seven cards. With no opposing play, six needed the same number of inputs and Underdome saved one. An unmatched Supercorridor with only a possible breaker boost added no stop. [Turn decisions](tests/engine/turnWindowChoices.test.ts), [legacy run saves](tests/engine/earlyChoice.test.ts) and [recorded puzzle timing](tests/server/puzzleSolution.test.ts) passed. The full suite passed 2,825 tests, including resuming before and after Clearinghouse damage. All 54 official puzzles, the build, schema and language checks and release-note validation passed. Physical devices, screen readers and independent translation review remain untested.

## Paid abilities before server effects · December 10, 2026

The [two-seat walkthrough](tests/audit/approachChoices.mjs) passed on all 68 emulated setups in Chromium and WebKit, including short landscape, every iPhone Duo layout, rotation, safe areas, both hinges and mixed input. Used No Free Lunch before paying Manegarm, passed via Timing before choosing Baker’s destination and rezzed Spin Doctor to fund Anoetic Void. Checked card details, the timing explanation, both seats’ private waits and cancellations, and the separate selection of two cards from HQ. Used Rising Tide during the Corp’s turn, in response to a rez and with no clicks left. All 12 translations passed the two-seat walkthrough at 320 × 568 and 568 × 320 in both browsers.

Repeated the [movement walkthrough](tests/audit/movementChoice.mjs) and recorded wins with a breaker boost, a Baker redirect and a Cayambe payment across all 68 setups. Chromium treated rapid taps at the same spot as a double tap in one Baker case and 13 Cayambe cases. Tapping the center of the HQ tile or spacing the two taps by half a second worked. The double-tap guard remains in place. Also reviewed the waiting and interruption messages in Traditional Chinese at 390 × 844.

The [engine checks](tests/engine/earlyChoice.test.ts) cover recovery, private responses, a hidden defense and a bluff, competing effects, explicit stops and a change to Cayambe Grid’s toll. The [recorder](tests/server/puzzleAuthorPlay.test.ts) verified a winning Manegarm line. The [multiplayer test](tests/server/preparedResponses.test.ts) checked both spectator seats and shared replay after a canceled payment. All 2,814 game tests, 54 official puzzle solutions, the build, schema and language checks and release-note validation passed. Physical devices, screen readers and independent translation review remain untested.

## Paid abilities before jacking out · December 10, 2026

The [two-seat and puzzle walkthrough](tests/audit/movementChoice.mjs) passed on all 68 emulated setups in Chromium and WebKit, including short landscape phones, every Duo layout, and rotation with an interrupted choice. Checked both movement choices, the private queue across a reload, a Corp interruption, changing the choice, and Approach & pass.

Rechecked the prompt without duplicate ability buttons. Inspected a highlighted card and backed out, spent credits directly from another card with Quick Play on, then opened and dismissed the identity review with Quick Play off after an interruption. In the recorder, used the identity button to install a breaker, paid for a boost from that card before approaching an unprotected server, and verified the win. Repeated activations on Hyperbaric kept its power counter visible and left both movement choices available on all 68 setups. The updated help and interruption flow passed in all 12 translations in both browsers at 320 × 568 and 568 × 320. The build, 350 UI and movement tests, language and schema checks and release-note validation passed for this UI revision.

Earlier timing checks also covered Traditional Chinese in both browsers at 390 × 844, 382 × 580 and 594 × 368. After WebKit navigation timeouts during a rebuild, repeated the full matrix with a stylesheet check and batched WebKit runs.

Rechecked the Runner’s waiting message for approaching R&D, approaching the next ice and jacking out across all 68 setups. All three messages fit in all 12 translations at 320 × 568 and 568 × 320 in both browsers. At 390 × 844, disconnecting the Corp preserved the Runner’s choice and showed an offline indicator. Reconnecting cleared the indicator. WebKit needed one retry to close the Corp tab.

For the timing change, all 2,799 game tests and all 54 official puzzle solutions passed, including [movement timing](tests/engine/movementChoice.test.ts), [multiplayer privacy and replay](tests/server/preparedResponses.test.ts), and recovery of older games with their original choices. All 12 language packs, schema checks and release-note validation passed. Physical devices, screen readers and independent translation review remain untested.

## Pauses while recording puzzle solutions · December 10, 2026

The [Runner](tests/audit/puzzlePauses.mjs) and [Corp](tests/audit/corpPuzzleBuilder.mjs) walkthroughs each passed all 68 emulated setups above. Used Pause next, all four individual window policies and Stop at all windows. Checked keyboard and touch, rotation, stepping back and forward, resuming after reload, private publication and guest playback. The guest retained Smart while the recorded line included the additional stops.

Checked the controls and dialog in Chromium and WebKit in all 12 translations at 320 × 568 and 568 × 320, plus Traditional Chinese at 390 × 844, 382 × 580, 594 × 368 and 1440 × 900. All 56 cases passed. Rechecked the compact button labels across all 68 layouts.

The [recorder tests](tests/server/puzzleAuthorPlay.test.ts) verified a paid ability at run initiation that Smart skips, playback of the win and rejection of invalid controls. Regular match recordings still omit private preferences. All 2,793 game tests, the build, language and schema checks and release-note validation passed. Physical devices, screen readers and independent translation review remain untested.

## Server roots and translated glossary links · December 10, 2026

Pinhole Threading in the Deck Workshop and the Field Guide passed in English and all 12 translations on all 68 Chromium and WebKit layouts above. The printed form of *root* opened the translated definition and found it in search. Checks covered hover, keyboard focus and Escape, tap to open and dismiss, switching input methods, rotation, tooltip bounds and return of focus. Signed-in table checks opened both the inline and full readers without advancing the game, rotating through the 13 languages across the same layouts. All devices were emulated.

After adding more printed spellings, both browsers passed again at 390×844 and 1440×900, plus Chromium at 390×844 with safe areas. These checks also opened and searched for Spanish *revélala* on Gaslight and Polish *kraść* on Trebuchet.

The [paragraph audit](TERMINOLOGY.md#glossary-links-in-translated-rules) compared all 620 constructed card faces with the previous matcher. All 32 faces with a Root link in English have it in every translation. Polish previously linked none and Russian linked 14. Across the 12 packs, 78 terms gained 8,405 links, counting each term once per paragraph. No previously linked term disappeared from a paragraph. This comparison checks presence. It does not verify every word choice or cover the separate Heist outcome text.

## Campaign, Heist and the second Home tap · December 10, 2026

Local Chromium at 4× CPU slowdown, with animated art and silent output. These are medians against `130df1ab`. Campaign used five pairs of fresh desktop browsers at 1440×900, changing only the heading. The audio comparison used eight fresh phone browsers per build at 390×844, with the normal touch default of music off. Two taps selected Skirmish and Heist about 100 ms apart.

| Measurement | Before | After |
| --- | ---: | ---: |
| Begin campaign, click to paint | 184 ms | 128 ms |
| Layout during Campaign entry | 86 ms | 12 ms |
| First audio context construction | 178 ms | 3 ms |
| Second tap, click timestamp to first listener | 212 ms | 24 ms |
| Second tap, click to paint | 260 ms | 60 ms |

In the English chapter heading, Chromium loaded PingFang SC for one ideographic space before requesting either the scene or the narration. Barlow Condensed now supplies the whole heading, with the gap set in CSS. The Korean gap widened by about 4 px. All other sampled gaps changed by less than 0.4 px.

**Plan a heist** opens the planner after the mode selection. The original 520 ms tap had no trace. Eight phone repeats on the old build took 120–168 ms, median 136 ms. Six during the full test suite took 120–176 ms, median 156 ms. Median input delay rose from 22 to 43 ms, while processing took 90 and 86 ms respectively. The traces show about 39 ms of style and layout while replacing Home and measuring the logo. Deferring the artwork didn't consistently help. The outlier remains unexplained and the planner is unchanged.

With sound enabled, the visible page preloads a 168-byte silent MP3 without playing it. The first Home button lets the browser paint and waits up to one second for the preload before opening Web Audio. Further taps still navigate. Only the most recent button sound is eligible to play, for 250 ms. A browser can skip the preload or require another gesture. Direct table input and explicit sound unlocks still open synchronously. With music on, the first score update runs in a separate task and builds the keyboard waves on their first note.

On desktop, even after preloading, opening effects and music together occupied the main thread for 51–53 ms in three runs. With separate tasks, the second click reached the listener before music setup in all five fresh desktop runs. In a separate five-round rapid benchmark of the final build, median second-click input delay was 27 ms on the phone and 15 ms on desktop. Median click to paint was 72 and 104 ms respectively. The desktop session in each round shared a browser with the phone.

To collect Chrome performance traces for Campaign and Heist or measure rapid clicks, run either command from `game/` with the Playwright paths above. The tour reports input delay, processing time and approximate presentation delay from Chromium's rounded Event Timing entries. The rapid run submits both inputs without waiting for the browser to handle the first.

```sh
NAV_TRACE_DIR=/tmp/trace7-menu ./with-bun ./postgres run node --experimental-strip-types bench/navigation.mjs
NAV_RAPID=1 ./with-bun ./postgres run node --experimental-strip-types bench/navigation.mjs
```

Across all 68 emulated Chromium and WebKit configurations, checks covered guest and signed-in navigation, focus, Continue, Previous, journal, rotation, Back and Forward, direct entry and reload. All 12 localized opening headings were sampled. Audio checks covered voice progress, settings, button cues, multiplayer unlock and rapid actions while preload was held, including muting on the destination. Eight configurations also exercised failed and timed-out preloads, rejected resume, expired activation and missing browser APIs. WebKit could skip the first button sound while resuming. Physical devices, audible output and production latency were not tested.

## Menu navigation · December 10, 2026

Compared the built game with `bd2c0de0` on localhost in Chromium at 4× CPU slowdown. Each row gives the median of five real taps or clicks, from pointer down through the next animation frame and a timer. This estimates when the browser could paint the destination. It excludes later work and server replies.

| Navigation | Before | After |
| --- | ---: | ---: |
| First Deck workshop visit, 390×844 | 366 ms | 87 ms |
| Repeat visit, 390×844 | 81 ms | 49 ms |
| First Deck workshop visit, 1440×900 | 292 ms | 169 ms |
| Repeat visit, 1440×900 | 112 ms | 82 ms |
| First Heist plan, 390×844, muted with tips off | 249 ms | 142 ms |

The workshop runs used normal artwork and sound settings with silent output. Each round opened a fresh browser for the phone, then a fresh desktop session in that browser. Starting the audio device could still block the next input after the first Home navigation. On the phone its median startup time was 208 ms. The workshop builds the hidden catalog on demand, starts with 24 cards and sorts translated titles without translating every card's rules. Loading the credit symbol early reduced first Heist layout time from 101 to 13 ms.

The welcome and river trains now sample their fixed curves once. In three fresh Chromium pages at 4× slowdown, median setup on Welcome fell from 245 to 4.8 ms. Dawn and dusk fell from 84 and 22 ms to about 1 ms each. At 1,000 positions along each route the largest change from the old sampler was 1.18 source image pixels.

To repeat the menu measurements, build the game and use the Playwright paths above. From `game/` run `./with-bun ./postgres run node --experimental-strip-types bench/navigation.mjs`. The [benchmark](bench/navigation.mjs) reports the frame estimate, Chromium's rounded click-to-paint time when available, and the longest task of at least 50 ms starting after that frame and before the next input. It includes all five Home modes.

On the final build, 105 clicks per size included selecting modes, opening screens and returning Home. Median click-to-paint time was 48 ms on the phone and 64 ms on desktop. The 95th percentiles were 136 and 176 ms. One phone Heist tap took 520 ms while other checks were running. The other four took 112–144 ms. Campaign had the slowest desktop median at 208 ms. In two unthrottled rounds, phone Heist took 40–48 ms and desktop Campaign took 184–192 ms. These are local samples with animated artwork.

- **Navigation** passed all 68 emulated layouts above. Checked guest and signed-in menus, fresh private links, Learn, Skirmish launch and resume, puzzle return focus, Campaign, Heist, lobby, Back, Forward and reload. Opened the workshop catalog by touch, keyboard and widening the viewport. Checked more cards, editing a new deck, testing it in Skirmish, hover previews, focus and a search across pane switches, rotation and language changes. Distributed the 12 translations across layouts.
- **History** passed all 68 with a filtered second page. Checked leaving during table restoration, scroll, immediate replay navigation, changing filters during refresh and disabled sharing and export until the reply. With a 300 ms request delay, median time from browser Back to rows in an animation frame fell from 317 to 7 ms at 382×580, 568×320 and 1440×900 in both engines. After clearing the busy state on a failed or offline refresh, repeated retry, reconnect and session changes across all 68. No rows from the prior account appeared.
- **Motion and audio** passed all 68. Checked the welcome train and both river scenes on entry, pause, resume and reduced motion. At 320×568 Chromium marked the unused credit font unloaded after changing motion preferences. The retry confirmed it was available when prices appeared with no second download. Audio unlocked on the first Home gesture with output silenced. Physical devices, audible playback and live network latency were untested.

## Optional puzzle hints and explanations · December 10, 2026

The [Corp author](tests/audit/corpPuzzleBuilder.mjs) and [guest](tests/audit/puzzlePages.mjs) walkthroughs passed all 68 emulated layouts above. Cleared both hints and the explanation, recorded a win and published a private link directly from the result. Played two private puzzles as a guest. One had only the second hint and the other had starting intel but no hints. Checked rotation, hint numbering, the absence of empty notes, and playback before and after solving. With all notes empty, opened the goal during a Runner encounter and returned to the breaker controls. Fixed a stray goal prefix on the return button on short screens and repeated the encounter check at all 68 layouts.

The server accepted private and public editions without prose, rejected invalid positions and incomplete solutions, and retained the official catalog's requirements. All 2,789 game tests, the build, language and schema checks and release-note validation passed. Physical devices, screen readers and independent translation review remain untested.

## Building and sharing puzzles · December 10, 2026

The [Runner editor](tests/audit/puzzleBuilder.mjs), [Corp editor](tests/audit/corpPuzzleBuilder.mjs), [sharing](tests/audit/communityPuzzles.mjs) and [official library](tests/audit/puzzlePages.mjs) walkthroughs each passed all 68 emulated layouts and input configurations above. Checked both seats, editing hidden cards, creating a remote, solver preview, recording, step back, replacing moves, downloading JSON, reopening a draft and repairing a solution after a change. Checked card search, rotation, keyboard and touch, safe areas and hinge placement.

Published by link, opened the link as a guest, switched to public, searched by author, restored focus on return, unpublished, deleted and reopened the guest's original attempt. Used isolated accounts and disposable PostgreSQL schemas. Separate checks covered a conflicting edit in two tabs, recovery after reload, private keys in browser history, a second page of public puzzles, and all three daily picks with a community puzzle present. The [server tests](tests/server/puzzleDrafts.test.ts) cover durable editions, revocation, expired attempts and authorization. The [recording tests](tests/server/puzzleAuthorPlay.test.ts) cover hidden information, portable moves, invalid edits, partial breaks and multi-turn play.

Started with an empty board at all 68 layouts. Changed identities, solver and turn limit, placed an agenda, adjusted advancement, moved unrezzed ice, reordered R&D and added a stolen agenda. Removed a remote's last card and restored it with Undo. Sampled official multi-turn play and both Match Point plans at 13 layouts each, and Daily Three at eight. Replayed 50 official puzzles with unscripted opposition through the recorder.

Checked the library and sharing screens in English and all 12 translations at 320 × 568 and 568 × 320 in both browsers. Reopened and shortened an oversized draft and checked literal player text and card links in Simplified Chinese. All 2,788 game tests, build, language and schema checks and release-note validation passed. Physical devices, screen readers and independent translation review remain untested.

## Heist invitation and borrowing help · December 10, 2026

The Invite spotlight and persistent loan help each passed the 68 layouts above. Checked the replacement target, earned and locked loans, Vera with and without a natural Audit, the invitation preview, a second lender, the raid panel and Deck. Checked card inspection separately from help, changing the deck, hover, keyboard focus, touch, rotation, Escape, dismissal and replay. Used Option-Tab for button focus in WebKit.

Distributed English and all 12 translations across the walkthroughs. Also checked each language on small phones. The spotlight checks used 320 × 568 and inset 667 × 320 in Chromium and 568 × 320 in WebKit. The card and Deck checks used 320 × 568 and 568 × 320 in Chromium. Fixed a Russian definition covering its trigger and a clipped German loan name. Tested in emulation, without physical devices, screen readers or independent translation review. The build, language and schema checks, release-note validation and 147 Heist tests passed.

## Heist plans and contact bonuses · December 10, 2026

Reproduced the lost Runner, Security, invitation, deck and opening hand on the previous build. Replayed the same choices on the built game at 1440 × 900 and 390 × 844. Checked Back, Forward, reload, separate accounts in the same browser, a new deal, loss of a loan and resumption of a live raid. The [planning tests](tests/heist/planning.test.ts) cover loadout legality, invitation and lender changes, and locked choices.

Planning, between-raid loot and Headquarters equipment each passed the 68 layouts above. Checked the six editable slots, opening support, map selections, independent lenders, cancelling and applying replacements, and returning with one or both equipment slots filled. Repeated three cases with the selected contact and lender IDs after a translated label changed while the page was loading.

The same layouts passed the Safehouse spotlights, invitation picker, district and raid details, card inspection and bonus progress. Checked recruitment, earned loans, outposts, Vera’s project, Escape, skip, replay, focus, rotation and callout placement. A WebKit window timed out connecting during a rebuild. The complete spotlight walkthrough passed again on the final build.

English and all 12 translations were distributed across the layouts. Also checked all 13 languages at 320 × 568 in both engines and at 667 × 320 with safe-area insets in Chromium. Fixed truncated invitation labels and overlapping district pins on shallow maps. Physical devices, screen readers and independent translation review remain untested. All 2,768 game tests, the build, language and schema checks and release-note validation passed.

## One decline per group of interchangeable copies · December 10, 2026

Backstitching, Heliamphora, Divested Trust and Malandragem passed the 68 layouts above. Checked the controls in English and all 12 translations, including short landscape, both mixed-input profiles and every Duo layout. Checked keyboard and touch, inspection, a mixed order, the two distinct bypass costs at Threat 4, and fresh choices at the next discard and steal. Retried cases where the board, viewport or language had not finished loading. Physical devices and screen readers remain untested.

The Corp can deal zero, one or two core damage with two Salvo Testings. After spending one Sericulture Expansion counter and choosing a target, the Corp can decline both remaining copies. Manual timing can still select a later copy. The AI and hints can decline the whole group. Pending choices and completed skips survived cold restoration across `e3256529`, `3750c0cf` and `34d23e57`. Older confirmations retain their original options until answered. An open Cupellation access gets fresh button IDs when the action gains its hosting purpose. The stale IDs were rejected, and every new choice resumed correctly. Checked both hosting outcomes with and without the new purpose. Costs, recordings and logs matched.

Checked both Cupellation buttons, their accessible names and the shared cost in every language at all 68 layouts. Chose one host per layout, varying the language and host, and verified where the card ended up after the run. The isolated suite passed all 2,763 tests. After switching the AI to the card's own bypass thresholds, all 555 AI and related timing tests passed again. The checkout build, language and schema checks, and release-note check passed.

## Heist system names and run credits · December 10, 2026

Compared all 14 system names with [2,054 Netrunner card designs and available translations](https://github.com/Null-Signal-Games/netrunner-cards-json/tree/92d6c9a4194844c77efdc3e1080ca7c76c23592b). The [name check](tests/heist/systemNames.test.ts) covers the archived English card list, all 613 playable designs, alternate faces, aliases, Runner kits and system names in English and the 12 translations. Adjusted the Italian and Korean names for Scrap Yard to keep them distinct from Loup’s kit. No system names still conflict.

The [run test](tests/heist/effects.test.ts) paid for an event and checked both sides of the 2-credit threshold. Reserve Cell and Tailwind paid automatically with 2 left. Only Tailwind paid with 3 left. The pool kept Tailwind’s credits after the run. Four synthetic saves from `34d23e57` resumed during access to the renamed upgrades. Trashed each upgrade, resumed and reopened the mixed-history replay. The local save preflight found 23 unchanged games, 44 with refreshed choices and none blocked.

The gallery, maps, briefing, finale tracker, log search and linked card inspections, debrief and What’s new passed the 68 layouts above in Chromium and WebKit across runs. Checked current and historical names, the four card forms, Classic and Overdrive, rotation, touch, pointer and keyboard. Rotated through all 13 languages. All 48 generated English SVGs fit in both engines. Shortened the Catalan and Japanese Scrap Yard labels. Used synthetic matches, including isolated browser fixtures after database contention, and simulated the return to the Safehouse. No live raid or physical device was tested.

Checked all 52 localized labels for the four renamed systems in the gallery at every layout. Tiles grow to fit a second line below the badge. Locked, equipped and unequipped systems stayed selectable without clipping or overlap. The build, language and release checks passed. All 2,765 tests passed across runs, including a retry of the affected server suites with two files running at a time.

## Direct confirmations and distinct access tools · December 10, 2026

Tested Backstitching, Heliamphora, Malandragem and Divested Trust in English and all 12 translations. Went directly to the ability when only equivalent copies remained. Inspected the card, skipped one or the group, used a copy and checked the next encounter, discard or steal. A mixed order with Perfect Recall kept the Corp's choice of which ability went first. Checked that picker in every language on desktop Chromium and sampled languages across all 68 layouts. Tested score-area counters, cards in different remotes, hidden cards, Salvo Testing's individual damage and a draw between Cyberdex payouts. Checked that the log still pairs Side Hustle deposits with their payouts.

Compared two Cupellations with different durations and two Lampades with different counters. Checked both hosting outcomes at run end, the alternate trash route, shared costs, board highlights and accessible names. The prompts and access tools passed the 68 layouts above in Chromium and WebKit, including rotation, touch, keyboard, folds and safe areas. Shortened the Russian confirmation and let paired controls adapt to long words. Repeated checks interrupted by local rebuilds, rate limits and stale translations. Physical devices and screen readers remain untested.

All 2,761 tests, the build, language checks and release history passed. Cold restoration from `e3256529` and `3750c0cf` kept the choices on nine pending decisions per build. Played every legal choice across upgrade and rollback, including recovery after five completed skips. Old order menus can finish before the shortcut applies. Rollback refreshes menus that lose a shortcut. The save schema is unchanged.

## Grouped abilities and declining repeated choices · December 10, 2026

The Archives and ice encounter walkthroughs passed the 68 emulated layouts above in Chromium and WebKit. Checked English and all 12 translations, including both Chinese scripts. Opened and dismissed the Archives picker, inspected a copy, declined one or all offers, and checked a second breach. Three Heliamphoras shared one button until a copy had a hosted card. Selected a specific copy on the board, kept Cupellation available after skipping Heliamphora and resolved a purge and agenda steals. Rechecked the stacked Archives controls across 32 narrow layouts and rotations. With three Backstitchings and two Malandragems, skipped one title, inspected and declined one copy of the other, then skipped the remaining two. Checked counts, labels, touch, keyboard, hover, rotation, safe areas and hinges. Physical devices and screen readers remain untested.

Compared a permanent Cupellation with a second installed by Beta Build. Both buttons showed the correct copy and accessible name across all 68 layouts in English and the 12 translations. Fixed a Russian title that overflowed in WebKit. Rotated through the languages when choosing the permanent copy and verified the card ended up on that host.

In the engine, three Heliamphoras and 15 faceup discards took one decline instead of 89 decisions, with all 15 accesses counted. Checked three Malandragems against three Palisades, fresh choices at each ice, the other optional bypasses, manual timing, newly discarded cards, and separate copies with different counters or temporary effects. Independent Mavirus accesses and Charm Offensive’s recorded titles no longer ask for an order. An access that could change the next effect still gives the Runner a choice.

Restored eight pending decisions in both directions against `e3256529` and played every available choice. All eight kept their keys on upgrade. An old prompt already waiting to order unused Heliamphoras after hosting refreshes its keys and can finish. Rollback refreshes menus losing shortcuts and can offer hosting again. Switching back and forth during the same run can offer an optional skip on one manual prompt. No automatic answer was submitted. The save schema is unchanged.

The build, append-only release notes, language checks and all 2,755 tests passed. Repeated the full suite with five workers after fixing a replay caption and encountering local test-server startup failures. Layouts affected by temporary worker or database connection errors passed on retry.

## Combined payment and display changes · December 10, 2026

All 2,739 tests, the build, release history and 12 language packs passed together. Rechecked catalog subtypes, spectator click costs and the Archives shortcut at 382×580, 568×320 and 1440×900 in Chromium and WebKit. The Chromium payment sequences passed at 390×844, 568×320 and 1440×900. Restoring between choices preserved one click per hosted install or play for both seats and spectators, including a split payment. Verified the combined build on port 4317. The full emulated layout checks for each change are recorded below.

## Deck workshop subtype layout · December 10, 2026

The list view passed all 68 emulated layouts in the responsive matrix above. Checked Bring Them Home and four-subtype ice in English and both Chinese scripts, including short landscape, every iPhone Duo size, hinges, safe areas and mixed input. At 320×568, both of Bring Them Home’s subtypes fit on one line. Checked empty and restricted searches, changing quantities, gallery and list views, hover, keyboard focus, touch, opening and rotating the inspector, and the accessible subtype text. Confirmed that search finds printed subtypes and ignores the removed effect summaries.

Sampled the other ten translations at 320×568, 568×320 and 1440×900. At 320×568, checked all 613 cards in both browsers with Corp and Runner decks in English and all 12 translations. All subtypes fit and the copy controls remained clear. In Chromium, the closing Japanese parenthesis on AirbladeX extends 3 pixels into the 6-pixel gap before the cost. Verified that it remains visible and clears the cost.

All 2,721 game tests, the build, release history and language checks passed. Verified the preview’s browser bundle, styles, release notes and language packs on port 4317. Physical devices and screen readers remain untested.

## Archives, click costs and card subtypes · December 10, 2026

Used the shared responsive runner with the built game and isolated PostgreSQL schemas. The catalog, Archives picker, match log and opponent recap walkthroughs each passed all 68 emulated layouts in Chromium and WebKit, including short landscape, every iPhone Duo size, hinges, safe areas and mixed input.

- In the deck workshop, checked Bring Them Home and a four-subtype ice in English and both Chinese scripts at every size. Tried restricted and empty searches, changed quantities, switched between gallery and list, inspected cards and rotated the screen. Checked focus, hover and the accessible subtype description. Sampled the other ten translations at 320×568, 568×320 and 1440×900 in both browsers.
- Opened Archives with 15 ordinary discards, two agendas and Mavirus. Tried leaving a single card, returning to the board, reopening the picker and declining Cupellation from the picker or board. The ordinary cards resolved automatically while the agendas and Mavirus remained selectable. Checked all 12 translations at 320×568 and 568×320 in both browsers.
- Watched a public match in Traditional Chinese, reloaded and flipped the board, then opened the Runner’s replay in English. Compared free draws, paid draws, repeated credits and a purge. Checked icon labels, search, details, rotation and private card inspection. Opened and dismissed the opponent recap on small screens and checked the recent log where it was visible. A separate local replay showed the two-click cost of a Double beside the one-click actions with a repeat count.

Rules tests covered two copies of Cupellation, manual timing, a new hidden card, the server root, a purge, another ability and a second breach during the same run. Opened an order and an access saved by `303bb490` with their original keys. The decline survived recovery and appeared only in authorized replay views. The previous build could read the new position and resumed ordinary hosting prompts.

Cold recovery preserved a single click charge across replacement installs and variable-cost plays. The frozen Warehouse history caught a transient change to card state. Moving pending costs to private turn flags preserved its original outcomes. The log audit passed for 176 games and 168,332 views, checking price, seat and unique ownership. All 2,721 game tests, the build, release history and language checks passed. Verified the preview’s browser files, translated highlights and language packs on isolated port 4317. Physical devices, screen readers and native-speaker review remain untested.

## Clearing a payment · December 10, 2026

The Afterimage install and a five-source Winchester trace passed across all 68 emulated layouts in Chromium and WebKit. Checked Clear, typing, step buttons, board taps, inspection and hover. Pay stayed disabled until the cost was covered. Lowering a completed amount reopened the balance. Suggested restored automatic adjustments. Older offers and previously committed amounts still worked. Checked English and all 12 translations at 320×568 and 568×320. A separate 123-credit example in both browsers and all languages fit at four sizes without breaking words.

These walkthroughs used recreated positions and simulated submissions. The [payment sequences](tests/audit/paymentSequences.mjs) also applied a cleared Corp payment to the engine at 390×844, 568×320 and 1440×900. All 2,732 tests, language and release history checks and the build passed. Verified the new bundles on port 4310. Physical devices and screen readers remain untested.

## Runner payments, quick breaks and hosted cards · December 10, 2026

Two English table walkthroughs passed all 68 emulated layouts in Chromium and WebKit. With a freshly installed Euler, checked **Break all** for 1 credit to boost and 0 to break, a free break after boosting, and two selected subroutines for free. Checked the prices and actions for Odore, Penrose and Utae. Played Privileged Access from Bling through both the decision panel and the hosted card, and installed Botulus from Bling onto the chosen ice.

The browser checks used local tables and verified the submitted choices. Separately applied the reported plays and reloaded the resulting saves locally. The duplicate event stayed in the grip. Chromium suppressed some rapid taps as double taps, so the passing runs allowed half a second after opening the hosted cards or switching breaker examples. These walkthroughs used touch and mouse. Keyboard, rotation during a choice and physical devices were untested.

Two payment walkthroughs passed all 68 layouts. Switched among English and all 12 translations at 320×568 and 568×320 in both browsers, rotating languages elsewhere. Checked the Afterimage install, a five-source Winchester trace, simultaneous bonus and damage hints, trash on empty, saved commitments and older offers. Typed amounts, used the step buttons, reset, toggled manual funding and submitted the full split. Tapping the card scrolled its row into view and stopped at the limit. Checked inspection, hover and that Pay stayed visible on short screens. These walkthroughs used local projections, simulated submissions and some synthetic warnings. Physical devices and screen readers remain untested.

The [payment sequences](tests/audit/paymentSequences.mjs) applied the choices from both seats in Chromium at 390×844, 568×320 and 1440×900. Tapping each of two identical Cezves chose that copy. A two-player WebSocket check restarted a local PostgreSQL room during a payment, spent from just the second Mantle and the pool, and reopened the history after another restart. The split took one decision. The other player couldn't see the draft. Wrong-seat, stale and duplicate submissions failed.

Replayed all three legal install splits in the reported run. With no Methuselah credits spent on the install, both Afterimage’s bypass and the boost followed by a full break of Ansel 1.0 worked. Updated the Service Entrance and Leapfrog demonstrations to spend the same amounts they used before the new prompts. All 580 historical recovery samples kept their expected outcomes. The comparison checks the new payment hints separately at restore.

All 2,731 tests, 54 puzzle solutions, language and release history checks and the build passed. Recovery checked 67 local games. Of those, 44 needed at least one menu reissued and none were blocked. Verified that the restarted server on port 4310 served the new HTML, JavaScript and CSS.
