# Trace Seven · Beta test results

## Interrupted moves and write diagnostics · December 16, 2026

All 68 [responsive layouts](#responsive-ui-checks) passed with reduced motion, including short landscape phones, every iPhone Duo size, fold and safe-area overrides, and both mixed-input modes. In the local game, opened and read What’s new, dropped an opening-hand decision before delivery, reconnected and verified one saved decision. Held an off-turn concession until the opponent took a credit and verified one result. Dropped a Heist abandonment and verified the reconnect ended the attempt. WebKit timed out loading the home page at 540×720 and 720×540 during the initial run. Both passed the same walkthrough on rerun. Used disposable PostgreSQL schemas and simulated socket interruptions. Physical devices and screen readers were untested.

The [restart test](tests/server/databaseRestart.test.ts) interrupted PostgreSQL after the board write and before the receipt insert. The recovered move committed once. The [replica tests](tests/server/replicas.test.ts) covered concurrent recovery, receipt eviction and an off-turn setting that leaves the revision unchanged. The [telemetry test](tests/server/gameTelemetry.test.ts) delayed commit by 600 ms with a deferred trigger. The observer reported the PostgreSQL wait as `Timeout` / `PgSleep` and the write succeeded. The [tracing tests](tests/server/tracing.test.ts) exercised recovery and rejection sampling with the ordinary queue full.

## Responsive UI checks

Run Chrome profiling in the background. The [gameplay benchmark](bench/play.mjs) uses headless Chrome and verifies hardware compositing and rasterization. Keep offscreen results separate from display measurements. Only opt into a visible window when the person using the machine requests it.

For every UI change, walk through **each affected interaction** in Chromium and WebKit at the 29 sizes below. Use touch for phones and tablets, and pointer and keyboard for desktop. Repeat in Chromium with the eight display and safe-area overrides. Check all ten iPhone Duo sizes as ordinary windows too, since the browser may report no fold.

| Layout | CSS viewport sizes |
| --- | --- |
| [iPhone Duo](https://webkit.org/blog/18486/webkit-features-for-safari-27-1/) | 382×580, 382×618, 594×368, 594×406, 669×867, 669×902, 951×585, 951×620, 385×571, 385×609 |
| Other phones | 320×568, 568×320, 375×667, 667×375, 390×844, 844×390, 932×430, 812×320 |
| Tablets and windows | 540×720, 720×540, 768×1024, 1024×768, 820×1180, 1180×820 |
| Desktop | 1280×600, 1280×720, 1366×768, 1440×900, 1920×1080 |
| Chromium with mouse and touch | 1440×900 twice, with the mouse primary and with touch primary. Both report two touch points and support mouse hover. |
| Chromium display features | Side by side at 1114×720 and stacked at 720×1114 with a 34px hinge. Repeat with a zero-width fold at 951×585 and 669×867. |
| Chromium safe areas | 47px on both sides and 21px at the bottom at 844×390, 667×320 and 933×392. 47px at the top and 34px at the bottom at 390×844. |

Use the [shared Playwright runner](tests/audit/responsive.mjs) for new walkthroughs. The [replay example](tests/audit/replaySharing.mjs) checks the sharing dialog, rotation, move links, guest access, reload and revocation. Run it from the game directory with Playwright, Chromium and WebKit installed. For external installations set `PLAYWRIGHT_MODULE` to the module entry point and `CHROMIUM` and `WEBKIT` to the corresponding executables.

```sh
npm run build
./with-bun ./postgres run node --experimental-strip-types --test tests/audit/replaySharing.mjs
```

Call `responsive(name, walk)` with the interactions for the feature you changed. Each layout gets its own server and disposable database schema. Use `open(path, peer)` for a signed-in player, `open(path)` for a guest and `press(locator)` for taps or clicks. The runner checks the viewport and display overrides. Include assertions for the visible result and layout of your own controls. Keep the sizes here and in the runner in sync.

The two mixed-input runs bring the total to 68. In both, `press` clicks with the mouse and `mixedPrimary` identifies the primary device. Check that moving the mouse still reveals controls and previews. For a hand card, check both its lift and the matching preview. To switch inputs in the same session, use Chromium’s `Input.dispatchTouchEvent` and then move the mouse again. Enabling Playwright’s `hasTouch` here would turn off mouse hover.

- Start with the built game and isolated test accounts. [Mute browser audio](tests/audit/muteAudio.js) before loading the page. Use real taps and clicks, and verify the result of each action. Include the relevant signed-in, guest, empty, error and permission states.
- Turn the same session sideways and back with a selection or dialog open. Check that state survives, text wraps, and controls stay reachable after scrolling. Check focus, dismissal and the return path. For navigation changes, also open a link in a fresh tab, reload it and try Back and Forward.
- Inspect short landscape screens, safe areas and both hinge orientations. Check for horizontal page overflow, covered controls, controls under a notch or hinge, and dialogs that spill across panes. Use screenshots to investigate any failures.
- Verify the emulation itself. In Chromium, set `displayFeature` and `devicePosture` together in `Emulation.setDeviceMetricsOverride`. Check the appropriate `horizontal-viewport-segments` or `vertical-viewport-segments` media query after navigation. Use `Page.captureScreenshot` for these cases, since a Playwright screenshot can clear the fold. Check safe-area values through CSS `env()`.
- Record the screens, interactions, browsers and exceptions in the dated results below. Identify emulation and any gaps in physical device coverage.

## Grip damage and R&D trashes · December 16, 2026

- Played both seats through net damage from Urtica Cipher with partial prevention in Chromium and WebKit on [all 68 responsive cases](#responsive-ui-checks). The Corp saw the exact public losses in order, including duplicates, with a Grip → Heap label. Neither the names of cards remaining in the grip nor individual hand positions were exposed. Checked the source, calculation, separate earlier hits, one and three lost cards, stationary recap, lethal damage without a card loss, modal dismissal and rotation. Checked artwork, fit and input during the effect. All 204 Corp presentations on `41886e4f` included artwork, even with a five-card history at 667 × 320 with safe insets. An earlier version ran out of room on a third rapid hit.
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

- Exercised [all 68 cases](#responsive-ui-checks) in Chromium and WebKit, including the ten Duo sizes, both primary pointers in mixed input, short landscape, safe areas and both hinge orientations. Checked hover, keyboard and pinned previews, the hand lift, drag cancellation, card selection, rotation, scrolling and updated notes and counters. WebKit touch hold used simulated pointer events and passed at 669 × 902 on retry.
- Ran the [rapid-action walkthrough](tests/audit/rapidActions.mjs) with extra observations. The same number remained on the card, the final change read `−3 ×3`, and there was at most one payment outline. When the final click panned the mat on short layouts the first version removed the tally early. After updating the live tally through the pan, all 68 cases passed. Checked undo, the stop before scoring an agenda, repeated tag removal and an ability at zero clicks. Repeated the walkthrough to check that all advancement trails shared a parent and remained inside the viewport. Caught overlapping trails in 67 of 68 cases.
- Checked guest sign-in and recovery, navigation, settings, the opponent hand modes, a grouped remote's install management, drag replacement and ordinary install, turns, inspection, Gain and a run with pass and jack out. Compared the old and new compact spacing. Used synthetic controls in the live panel for paired commands, choice badges on ice and an account conflict dialog. WebKit used mouse drag in touch contexts. Restarted one stalled WebKit run and completed the outstanding layouts. No physical devices were tested.

### Limiting style work in the decision panel

After the two install drops, further invalidation traces showed that inserting a log highlight made Chrome reconsider hundreds of unrelated descendants of the decision panel. Moving the scroll adjustment to a later callback merely delayed that work. The panel now exposes the log mode and presence of the subroutine picker it has already computed. In a separate install trace this lowered the total number of elements restyled, counting repeats, from 637 to 408 during the commit and 658 to 194 just afterward. Log and chat still anchor synchronously.

- Used the `48169844` browser bundle in disposable matches on all 68 layouts. Checked Inspect and Back, rotation, new chat messages while reading, resizing the feeds, following the latest entries, Gain, installing from hand, Run HQ and opening the log. Compared the state attributes with the original descendant selectors during updates. The full matrix used a scratch server with limited card art. Rechecked 382 × 580, 568 × 320 and 1440 × 900 on both engines with the checkout’s complete assets.
- On the same 68 layouts, ran the Last Word puzzle through an encounter. Selected and cleared rows, broke both subroutines, opened hints, stepped back, restarted and viewed the solution and its log. Checked that the subroutine picker and log states matched the original selectors throughout.

## R&D trashes, card readers and the live decision panel · December 16, 2026

- Ran [the responsive matrix](#responsive-ui-checks) in Chromium and WebKit, including all ten Duo sizes, short landscape, folds, safe areas and mixed input. Used isolated two-seat matches. Checked one faceup R&D trash on access, one facedown R&D trash with three chosen HQ cards, four facedown cards together, and a stationary recap with reduced motion. Checked names, agenda points, the orientation of the cut, clearance from the controls and seats, the Runner’s projection and dismissal on Escape or rotation. The recap stayed clear of the hand. The large single reveal can temporarily cover it. On phone and desktop a subsequent credit action preserved the reading time, and input interrupted the effect.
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

- Used the [retry audit](AI.md#avoiding-repeated-failures) with both versions of the Corp, the same rules and Runner from `9ba97e51`. All 4,500 deals finished with each version. Basic credits fell from 39,463 to 39,123, including 1,847 to 1,473 at a bank of 14 or more. Nine-click streaks fell from nine to two. The Corp won both remaining cases (`corp-forward-602` and `corp-confirm-419`), where HQ held agendas behind stronger protection than the remote. Five purge and four reinstall flags remained.
- Used `corp-cycles`, `corp-idle`, `corp-tempo` and `corp-forward` during development. Lowering the threshold for speculative draws too lost 18 more games than the baseline and exhausted R&D eight more times on those 3,600 deals. Kept the higher draw threshold. On the separate 900 `corp-confirm` deals, high-bank credits fell from 373 to 310 and wins went from 509 to 511. Across all five sets, wins went from 2,479 to 2,481 and losses to exhaustion from 82 to 83. These results show less stalling without establishing a change in playing strength.
- Opened, scrolled and dismissed the release notice in an isolated fixture in English and all 12 translations on the 68 Chromium and WebKit profiles above. Checked rotation in ordinary windows, safe panes, keyboard controls and focus return. No physical devices tested.
- All 2,953 tests passed on a full rerun after a guest account test hit a broken pipe. Checked the build, release history, 12 language packs, 54 puzzle solutions and 72 local saves. Verified the restarted server served the new build.

## Skirmish Corp defenses and scoring · December 12, 2026

- Compared both pilots before and after the change on the same rules and 1,800 deals. Used the [retry audit](AI.md#avoiding-repeated-failures) with `corp-cycles` and `corp-idle`. All games finished. Corp flags fell from 14 to 6. Three credit streaks, two forced returns to HQ and one purge streak without replacement ice remain. Corp wins rose from 962 to 971. Both seats changed, and these deals helped find the fixes, so this is not an independent strength test.
- In `corp-cycles`, deal 236 went from six consecutive purges to two on separate turns. The Corp won four turns earlier. Medium won deal 480 by purging to restore a scoring remote. Hard won deal 530 on turn 22 after freeing the remote instead of exhausting R&D on turn 31.
- All 2,945 tests passed in the shared checkout, including the media checks that needed the full local art library. Verified the build, release history, all 12 language packs, 54 puzzle solutions and 72 local saves.
- Checked the Corp release notice in English and all 12 translations in an isolated fixture on all 68 emulated Chromium and WebKit profiles. Text remained reachable through ordinary rotation, closing, keyboard reopening and Escape with focus return. Display and safe-area overrides stayed fixed. Physical devices and live accounts were untested.

## Skirmish run planning and repeated decisions · December 12, 2026

- Replayed four failed trips through the same HQ defenses and a fifth after another ice was installed. Hard chose to build its rig in each position. It kept the earlier two-access run and preferred to install and draw when given enough credits for a single blind access.
- Both 900-game [retry audits](AI.md#avoiding-repeated-failures) finished, using prefixes `retries-1212` and `retry-check`. The longest game took 630 decisions. Eleven games triggered review. Repeated stops spent tags or Corp resources, or involved a random discard. In the first sample, deal 98 went from 20 stops by one piece of ice to two stops in the entire game and a Runner win on turn 11.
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

## Replies to bug reports · December 10, 2026

All 68 emulated layouts passed in Chromium and WebKit, including the ten iPhone Duo sizes, short landscape phones, the fold and safe-area overrides and both mixed-input modes. Checked the new release note, the signed-in report form, empty state, cancel, submission, saved report number, dismissal and guest sign-in prompt. On touch screens the draft survived rotation and back. Checked the privacy disclosure, account requests link, reload and Back and Forward navigation. No physical devices were tested.

The server test delivered a signed-in report to a local mail capture with the verified account address for replies. It ignored forged recipient and reply fields. Separate PostgreSQL checks covered the online upgrade, runtime permissions, retries and keeping the saved report available after delivery.

## Shared puzzle selectors · December 10, 2026

The new zone and counter conditions preserved the reply for all 94 openings in Match Point and Branch Office with both tie orders. An imported puzzle chose a different reply after a hidden card left the stack. The live board and Watch solution concealed HQ and both deck orders, including after server recovery and rewind. Verified copy counts, counter totals, missing servers and malformed conditions.

All 2,714 game tests, 54 puzzle checks, the build, release history and language checks passed. Both updated definitions round-tripped individually through PostgreSQL. All 12 local puzzle saves were unchanged and all 67 local games passed recovery. Verified the restarted build on port 4310. The UI and replay format are unchanged.

## Conditional puzzle replies · December 10, 2026

Ran both tie orders against 62 Match Point openings and 32 Branch Office openings. Tested the losses from leaving either piece of ice alone, skipping the agenda advancement or installing Cleaver early. Both replies remain winnable from the intended opening in each puzzle. These checks cover the authored defenses. They do not prove optimal play through every continuation.

Played both plans in each puzzle across all 68 emulated layouts in Chromium and WebKit, including short landscape, every iPhone Duo layout and mixed input. Checked hints, Watch solution, the solved explanation and Restart. Three Chromium layouts per puzzle loaded the old build and passed on retry. Game decisions used a second connection. Checked the new text and both hints in all 12 translations at 320×568, 568×320, 382×580 and 1440×900 in both browsers. No physical devices or native-speaker review.

All 2,713 game tests, 54 puzzle checks, the build, release history and language checks passed. Verified conditional replies after rewind and server recovery, matching demonstrations, and fallback when a breaker is unavailable. Both individual JSON exports round-tripped unchanged. The local catalog update preserved all 12 puzzle saves. All 67 local games passed recovery checks. The restarted server on port 4310 served the final build and translations.

## Opponent plans in puzzles · December 10, 2026

The [Match Point and multi-turn walkthroughs](tests/audit/puzzlePages.mjs) each passed all 68 emulated layouts in Chromium and WebKit. Played both Match Point plans from the same opening, switched with Restart, and checked hints, the matching demonstration, solved insight and table layout. Repeated both plans in Branch Office and the library walkthrough on 15 configurations each, including short landscape, both fold orientations and mixed input. Game decisions used a second connection.

On both new puzzles, switched through all 12 translations with both hints open at 320×568, 568×320, 382×580 and 1440×900 in both browsers. Checked card links for all five new or revised puzzles. Physical devices, native-speaker review and unaided difficulty remain untested.

Both virus puzzles survived a purge. After Hours lost the exposed agenda with either an open server or a missed rez. Swapping the intended responses lost both plans in each new puzzle. Checked that reconnect and rewind preserve the plan, Restart changes it, and winning either plan earns a solve. An unavailable scripted install fell back to a legal action.

All 2,709 game tests, the build, release history and language checks passed. The PostgreSQL catalog matched all 54 source positions and 56 demonstrations over 730 solver moves. Verified a single-puzzle export and import, no changes to 12 existing puzzle saves, and recovery of all 67 local games. Rehearsed the combined release notes in a disposable schema and verified the restarted game on port 4310.

## Puzzle filters and turn counts · December 10, 2026

Both [puzzle walkthroughs](tests/audit/puzzlePages.mjs) passed on all 68 emulated layouts in Chromium and WebKit. Checked badges across all three pages, combined side, difficulty, goal and progress filters, search, Clear filters, Surprise me, return focus and Next puzzle. Checked rotation, hints, scoring, playback and rewind. Game decisions used a second connection.

Long translations initially clipped on desktop. After widening the menus, repeated both walkthroughs at all 12 desktop and mixed-input configurations. At 320×568, 568×320, 382×580 and 1440×900 in both browsers, switched through all 12 translations with filters selected and checked Surprise me and return focus. At the same sizes, advanced the browser clock to open daily picks marked **2 turns** and **3 turns**. Physical devices and native-speaker review remain untested.

All 25 focused puzzle and release tests passed, as did the build, language and release history checks. Publishing the catalog in a disposable database showed only the corrected puzzle highlight and recorded both IDs. Verified the restarted server on port 4310 against the checkout and browser build.

## Heist planning and first-time tips · December 10, 2026

The map, Safehouse, loadout and spotlight walkthroughs each passed all 68 emulated layouts above across runs. They used the built game, disposable PostgreSQL accounts and staged progress. Each walkthrough rotated English and the 12 translations among layouts. Chromium also ran the Floodplain spotlight in every language at 320×568 and 568×320, switching languages while it was open. This was not a full language-by-viewport matrix.

- Checked all 11 introductions, focus in the popup, tapping the highlighted control, dismissal, reload, replay from **?**, skipping and re-enabling tips. Checked rotation, panel bounds, safe areas, both hinges and horizontal overflow. Repeated the first Warehouse hand tip and support selection as a guest at 1440×900 and 390×844.
- Compared both middle sites, connected and offline exits, direct previews of later raids, return to the selected job, four Security levels and help for the watched server. Sampled Underway and Warehouse, locked tiers and resumed games with and without a diverted guard.
- Checked both opening choices, signature changes, replacing cards, presets, inspection, cancellation and free installs at Headquarters. Exercised districts, the Collection, invitations, outposts, changes to a packed loan and recruitment at debrief after a loss.

Early runs found overlapping translated pins, a narrow signature dialog, a tip appearing before its language pack and stale site names after a language switch. Retested the map and deck fixes against the final bundle in Russian at 320×568 and map fixes in Portuguese at 568×320 in both browsers. Repeated interrupted browser runs with fewer concurrent servers and waited for sign-in before navigation. These checks do not establish physical-device behavior, native-language quality or how well a first-time player understands the choices.

All 2,703 game tests passed with three workers. The Heist and save subset passed all 154 tests, including lender changes across the signature presets. The build, release-note history check and language checks passed. Verified the restarted local server’s browser assets and all 12 language packs against the checkout.

## Puzzle database migration · December 10, 2026

Ran the previous release’s initializer from `9542ca7b` and the new one under Bun on a disposable PostgreSQL 14 cluster. Migration 12 added 52 puzzles and granted the game login read access only. Exported After Hours, changed its ID and imported it twice with extra metadata. Both initializers accepted the resulting schema. The catalog still had 53 entries and the new export omitted the extra fields. A separate test upgraded under an active replica lease and preserved an editorial change on the next initialization.

Generated saves for the original 44 winning lines and checked all 607 records under Node and Bun. All 563 decisions resumed with the same action keys. In a rollback check, the old server could resume the original positions but needed the new build to open the eight new IDs. No production database was accessed.

Both [puzzle walkthroughs](tests/audit/puzzlePages.mjs) passed on all 68 emulated layouts. Checked search, filters, paging, home resume, hints, card inspection, rotation, scoring, replay, rewind and restart. In both browsers, a guest reloaded the library, retried a failed request and played a newly imported puzzle at 382×580, 568×320 and 1440×900. Checked an imported puzzle in all 12 translations at 320×568, 568×320 and 1440×900. Solves used a second connection. Physical devices remain untested.

All 2,700 tests passed at lower concurrency after a guest registration connection reset and a replica shutdown timeout. All 14 initializer tests also passed under Bun. Build, release history, language and save checks passed. Verified the served files on port 4310 and unchanged checksums for all 52 local definitions and 12 puzzle saves.

## Saved match totals · December 10, 2026

The [results](tests/audit/resultRequests.mjs) and [multi-turn puzzles](tests/audit/puzzlePages.mjs) walkthroughs each passed all 68 emulated layouts in Chromium and WebKit. Checked saved and expired results, delayed totals, retry, older-server fallback, Economy, replay jumps, Final board, log, Back and Forward, lesson expansion, puzzle rewind and restart. Checked the Credits spent help after rotation and in folded layouts. The browser tests simulated missing totals by withholding them from the snapshot. Server tests covered the final backfill scheduling changes, a real restart, alternating pods, a corrupt intermediate position and a rewind during backfill. Physical devices remain untested.

With 221 and 421 positions in memory, counting both seats took about 1.4 and 1.3 µs per decision. Recorded bytes stayed identical. In five alternating Bun worker runs, restoring the playable head took 18 and 23 ms of median CPU time. A separate verified scan for both scorecards took 58 and 97 ms. These measurements exclude SQL and queue wait. The two scorecards together took 578 and 582 bytes of JSON.

The isolated game run passed 2,683 of 2,685 tests. Two asset tests rejected the temporary copy’s symlink to card art. All six file tests passed in the checkout with real assets. The release history, build, type and language checks passed. Verified the served JavaScript and CSS on port 4310.

After the scorecard refactor, both walkthroughs passed again on all 68 layouts each. The isolated suite passed all 2,685 tests with local card art. After the final server changes and a concurrent AI update, all 36 focused tests passed in the checkout. A Bun worker rebuilt an older result, reported an incomplete recording as a failure and remained available for the next read. Totals matched the previous replay reader for both seats at all 642 positions in the two fixtures.

## Puzzle decisions in replay format · December 10, 2026

Compared all 663 solver decisions across 52 puzzles before and after conversion. The replay records matched, including physical card copies, modes and costs. Blanking the labels and reversing every menu still picked the same actions. Checked the database export in Node and Bun and verified that extra fields on moves and their nested card references were discarded.

The multi-turn walkthrough passed on all 68 emulated layouts again, including solution playback. Checked library navigation across a page boundary at 382×580, 568×320 and 1440×900 in both browsers. Repeated the six-layout language check below with structured moves. Solves used a second connection. Physical devices remain untested.

All 2,682 tests passed on rerun after a broken pipe in the guest registration test. The build, release history and language checks passed. Verified the served files on port 4310 and confirmed all 12 local puzzle saves were unchanged.

## Puzzle intel and imports · December 10, 2026

The [multi-turn walkthrough](tests/audit/puzzlePages.mjs) passed on all 68 emulated layouts. Checked **Hints** without starting intel in After Hours and Incubation, inspected hidden cards and a turn-history note in Dead Drop, and checked search, home resume, rotation, both hints, playback, progress, rewind and restart. Game decisions used a second connection.

At 320×568, 568×320 and 1440×900 in both browsers, switched through all 12 translations with an imported puzzle and checked the goal, card links, facts and original French prose. Physical devices and native-speaker review remain untested.

Compared the 52 exported positions with the previous catalog. Only intel changed, from 179 entries to 75. Seventeen positions omit it. Checked that adding unknown fields throughout the catalog preserved every supported field and winning line. All 2,681 tests, the build, release history and language checks passed. Verified the served files and all 12 puzzle saves after restarting on port 4310.

## Puzzle solutions on the board · December 10, 2026

Played After Hours and an imported version of Cover Charge on all 68 emulated layouts above. Checked both hints, card inspection, dismissal, rotation, playback and return to the attempt, the solved explanation, step back and restart. Watching never awarded a solve. The English walkthrough used a second connection for game decisions. WebKit at 844×390 timed out selecting the second puzzle after Back and passed on retry.

At 320×568, 568×320 and 1440×900 in Chromium and WebKit, switched through all 12 translations with the hints and move list open, jumped to the second turn and returned to the puzzle. Guest playback recovered after a failed request at the latter two sizes. Physical devices and native-speaker review remain untested.

All 2,670 tests, the build, release history and language checks passed. Both earlier JSON formats and the new database export played all 52 demonstrations to a win. Only the written steps changed in the catalog. Verified that the rebuilt files were served on port 4310 and that all 12 local puzzle saves were unchanged.

## Puzzle goals and starting intel · December 10, 2026

The [multi-turn walkthrough](tests/audit/puzzlePages.mjs) passed on all 68 emulated layouts above. Searched for a generated goal, opened it from the library, resumed from home, and inspected named cards on the board and in **Intel & Hints**. Checked focus on return, rotation with a hint open, progress, solution playback, rewind and restart. WebKit at 1440×900 timed out loading the library once and passed on retry. Game decisions used a second connection.

Imported a puzzle with French prose into disposable databases. Switched through all 12 language packs on the library and board at 320×568, 568×320 and 1440×900 in Chromium and WebKit. Checked translated card and server names, counts, links, layout and the original note, hint and written solution. Reviewed Six of a Kind in English and Simplified Chinese for the distinction between an unknown order and a specific deck position. Physical devices and native-speaker review remain untested.

On the same six browser layouts, opened an older puzzle with a prose goal and a new one without intel. All 52 demonstrations passed with both the original and updated JSON. Compared the database export with the bundled positions and verified that only goals and intel changed. All 12 local puzzle saves, including seven solves, were unchanged across startup. The restarted server on port 4310 served the rebuilt page, script, styles, manifest and all 12 language packs.

The release history and language checks passed. The checkout build passed on retry after an AI test failed during concurrent edits. All 2,656 tests passed in an isolated copy of the puzzle changes with the previously committed AI, a complete media build and a disposable database.

## Puzzle catalog and multi-turn play · December 9, 2026

The [library and multi-turn walkthroughs](tests/audit/puzzlePages.mjs) passed on all 68 layouts above in Chromium and WebKit. Checked paging, filters, search, Surprise me, return focus and Next across a page break. Played After Hours across two turns, rotated with a hint open, and checked Watch solution, the move list, match log, rewind picker, reload, stats, step back and restart. The goal count went from 0/2 to 2/2 and dropped back to 1/2 on undo. Resumed Incubation from the home screen.

On the same 68 layouts, imported a position into a running test server, retried a failed library request, opened the new daily pick as a guest and checked reload, Back, Forward and a fresh tab. Checked **Out of turns** and the reason for an early opponent win, then stepped back or restarted. An initial WebKit run stalled closing the extra tab. The repeat left it open until the test session closed.

Checked the filtered library, deadline and hints in all 12 translations at 320×568 and 568×320 in both browsers. The walkthroughs used emulated input, native select controls and a second connection for game decisions. Physical devices, native-speaker review and unaided puzzle difficulty remain untested.

All 2,640 game tests, the build, release history and language checks passed. Verified all 52 demonstrations and played the eight new lines over the game connection. Compared the database export with the release catalog. The original 44 positions and move sequences were unchanged. All 12 pre-existing local attempts, including seven solves, retained identical match records across initialization. The save audit found no blocked games. The restarted server on port 4310 served the rebuilt page, script, styles, manifest and all 12 language packs byte for byte.

## Localized card images · December 9, 2026

Checked the 620 standard card faces in each of 12 languages for title coverage, numbers and game symbols. In five older translations of Self-modifying Code, the wording already specifies a single program without using a numeral. Targeted review of timing, costs, zones, subtypes and grammar changed 85 inspector texts across 66 cards. Compared the 44 existing printings among them and [corrected five rules panels](TERMINOLOGY.md#local-card-images-and-flavor-text). The other 41 edits appear on newly typeset faces.

Checked layout, glyph coverage and complete text on all 2,815 new images, including 2,337 with localized flavor. Reviewed the smallest lettering at full size and checked the boundaries around badges and designer credits. A second render matched every new file byte for byte. The five corrected panels were applied to the pinned publisher PDFs. The server on port 4310 returned the expected build, all 12 language packs and all 7,440 image hashes. Chromium and WebKit each decoded the full image set.

All 68 emulated layouts passed, including every iPhone Duo size, short landscape, hinges, safe areas and both mixed pointer modes. Rotated through the nine languages with new images. Checked the language selector and release notes, searched by English and translated titles, inspected all ten card types and identity backs in the workshop and on both sides of a replay board, enlarged images, rotated screens, and expanded the English text. Seven Chromium layouts needed another pass after timeouts, an update notice during the build or a measurement that included panel padding. No text was clipped on recheck. Physical devices, every language on every layout and independent native-speaker review remain untested.

## Board refresh and result loading · December 9, 2026

Reproduced a cached **Match history → Result** sending the stats replay and log before the board refresh. Holding replies left the result and **Final board** usable. A fresh tab showed **Restoring the table…** until the first board arrived. Direct **Replay** showed **Loading replay…**.

The [result walkthrough](tests/audit/resultRequests.mjs) checks the request order with real server replies held at the browser. Tested cold and cached results, the final board while stats are pending, log access, rotation, direct replay, seeking and browser Back/Forward. Also ran the [sharing walkthrough](tests/audit/replaySharing.mjs) for move links, guest access, reload and revocation. Both passed across the 68 emulated layouts above. The result walkthrough waits for the initial account lookup before reloading because interrupting it raised WebKit page errors.

On Chromium desktop and short landscape WebKit, also injected a failed stats reply, retried it and entered Replay during the download. Playback reused the pending recording and kept the selected move after reload. Physical devices and production traffic were outside these checks.

## Open decisions after reconnecting · December 9, 2026

On all 68 emulated layouts in Chromium and WebKit, delivered new boards without advancing the move number. Chat preserved the open inspector in Cold Call and a partial two-card selection in Realloc. Updated visibility showed the Seen badge. Replacing the choices closed the inspector and cleared the partial selection. The engine accepted the new access and both newly selected cards. This walkthrough simulated network delivery.

Separately, kept Cold Call open in Chromium while switching local servers from `2498a34b` and `1eff5c9f` to the current build. The updated tab reconnected and accepted both an unchanged choice and a replacement choice without reloading. The oldest tab kept an expired button until **Refresh**. Clicking it left the match on the same move. Physical devices, production traffic and screen readers were outside these checks.

## Seen cards on the Runner’s board · December 9, 2026

On all 68 emulated layouts in Chromium and WebKit, inspected Cold Call after derez, access and a public reveal. Tried the badge, card back, server inspector and access picker. Moving from the back to the badge kept the same preview open and changed the action hint to **Inspect**. Checked keyboard focus, a hold without making a play, ordinary selection, replay seeking and both seats in Heist. The 13 languages were distributed across layouts. Rotated a 320×568 phone with the preview open.

A second pass on all 68 layouts checked that a rewind cleared the inspector, a deferred right-click and any open preview of a newly unknown card. Checked the badge beside a hosted card and counters on stacked ice. After reducing the badge padding on overlapping cards, repeated the English and Traditional Chinese walkthrough in Chromium at 1528×794, 320×568 and 568×320. WebKit holds used simulated pointer events. Physical devices, screen readers and live multiplayer were outside this check.

Repeated the Runner and Corp interactions in Korean on all 68 layouts. Checked **확인됨** and **이전에 확인함 · 레즈되지 않음** on the Runner’s board and in the access picker. Checked **뒷면 · 레즈되지 않음** on Corp ice and upgrades and **레즈되지 않음** while inspecting and changing selections in the install picker. WebKit holds used simulated touch events.

## Derezzing starting cards · December 9, 2026

On all 68 emulated Chromium and WebKit layouts, checked the derez target in Cold Call, the resulting card back and inspector, replay seeking and the public log. Checked starting ice and an upgrade at Heist IV from both seats. The Runner saw a card back after derez and the Corp could still inspect its card. The rezzed neighbor stayed visible.

On desktop, checked that derez dismissed the open art preview in English and Traditional Chinese. Also rotated a 320×568 phone during access. Engine tests covered resuming a saved access choice and the Runner’s view throughout the puzzle solutions. Physical devices, screen readers and old saves in the browser were outside this check.

## Traditional Chinese print update · December 9, 2026

The inspector update changed 961 distinct rules lines across 610 faces. Three were corrected earlier. Rebuilt the other 607 plus Ballista, Karunā and No Free Lunch, whose original printings differed slightly from the existing wording. The [printer](TERMINOLOGY.md#traditional-chinese-rules-panels) uses the resolved inspector text for each face. Left seven matching originals untouched.

Checked every new rules panel for complete text, symbols, stray ink and fit. Inspected contact sheets and the tightest layouts. Two independent imports from the nine pinned PDFs produced identical WebPs. The build, release history, language checks and a separate type check of the print script passed. Verified the restarted server’s bundle and the hashes of all 620 Traditional faces.

In Chromium and WebKit, decoded all 620 images and checked 15 faces spanning all 10 card types in the Workshop and on a replay board. All 68 emulated layouts passed, including every iPhone Duo size and both pointer modes. Checked English and Chinese search, hover, inspection, identity backs, enlarged prints, English rules and rotation. Rechecked the affected sample and all image hashes after refining the program corners and punctuation. Physical devices, live games and independent Chinese proofreading remain untested.

## Corrected Chinese card faces · December 9, 2026

Compared [Envelopment, Raindrops Cut Stone and The Wizard’s Chest](TERMINOLOGY.md#local-corrections-on-chinese-card-faces) with the inspector in both scripts. Rebuilt all six faces byte for byte and verified the restarted game served them. Changing the inspector text in a temporary pack caused the importer to reject the outdated panel. All nine Traditional publisher PDFs matched the pinned sources. The build and release history passed. The project check passed on retry after a concurrent card preview edit.

Both scripts passed all 68 emulated Chromium and WebKit layouts. Searched the deck catalog by English and Chinese title, inspected each card there and on a replay board, enlarged its image and opened the English rules. Checked the image hashes, inspector paragraphs, symbols, hover previews, dismissal and rotation with zoom open in ordinary windows. Physical devices and live multiplayer remain untested.

## Chinese card text and images · December 9, 2026

Compared all 620 Simplified Chinese faces with the [community sources](TERMINOLOGY.md#chinese-card-text-and-printings). Added 130 missing fronts. Replaced 209 remastered Ashes and Gateway faces, four corrected Borealis fronts and one corrected Elevation front. Kept the other 276 images and all Traditional Chinese images. Compared illustrations against the English cards and reviewed the titles of the 344 imports. Rebuilt one reverse and the retained Midnight Sun images from their pinned sources. Checked the local server against the build for all 1,240 Chinese image URLs.

Checked both scripts against the current rules for all 613 cards and seven extra identity faces. Numbers, symbols and paragraph breaks matched. Each of the 712 Simplified and 625 Traditional names and aliases resolved in search and deck import. The build, release history, language checks and 333 UI tests passed.

Both scripts passed all 68 emulated layouts above. Opened and dismissed What’s new, searched the Field Guide, imported a deck, searched the catalog by English and Chinese titles, filtered by subtype, inspected and enlarged the translated face and opened the English rules. Both 战旗 and 旗帜 found Banner. Used hints and solutions across four puzzles, rotated with notes open, encountered ice and chose an extra R&D access. Six Chromium runs passed on retry after a concurrent build refreshed and the walkthrough waited for the preceding action to resolve.

Heist records and faction selection passed all 68 sizes in both scripts, alternating locked and unlocked Corp files. Checked the longer faction names, opened and dismissed the rival tooltips in an active Heist fixture in one script per layout, and rotated ordinary windows. Used local games and emulated devices. Physical devices, live multiplayer and independent native-speaker review remain untested.

## Bringing grip and HQ choices into view · December 9, 2026

On all 68 emulated layouts, checked Sebastião on receiving the tag and on reopening the pending offer. Installed or declined, including with a 17-card grip. Checked Audrey’s required payment through the tiles and **View board**. In HQ, put 22 ineligible cards before A Teia’s replacement and the ice offered by Key Performance Indicators. Checked the visible tap area before scrolling, then completed the replacement or chose a server. Checked rotation, delayed safe-area changes and keeping an eligible card already visible at the far end of the hand.

Manual scrolling interrupted the automatic pan. Keyboard selection, reduced motion, nine guided lessons, the browser choice sequences and all 333 UI tests passed. On desktop WebKit, hovering a card can cover its neighbor until the pointer moves away. The 13 languages were distributed across layouts. Physical devices, screen readers and live multiplayer were outside this check.

## Card portraits and action badges · December 9, 2026

On the 68 layouts above, opened and dismissed the illustrated card picker, inspected its source, returned to the grip or HQ and made the same choice from the board. Repeated the payment and install checks in all 13 languages at 320×568 and 568×320. A required payment with one eligible card still reopened without paying. An immediate install spent the quoted credit. Replacement review spent nothing until confirmation. Also checked ordered payments, hidden targets, searches, R&D ordering, receipts and reduced motion.

At 390×844, Audrey’s decision panel grew by 8 px and Sebastião’s two-card picker grew by 14 px. With Palisade open during a run on HQ, the rig and all eligible grip cards remained visible and tappable. On first opening Sebastião’s decision, the grip can be below the viewport. The prompt stays available. Long prompts such as Abaasy in Spanish can require scrolling on the smallest phones.

The 332 UI tests, nine guided lessons and browser choice sequences passed, along with the build, language and release history checks. Retested the Japanese and French captions at 720×540 separately from the intentionally cropped card art. One WebKit reader check timed out at 1920×1080 and passed twice on retry. Physical devices and screen readers remain untested.

## Fully Operational in the match log · December 9, 2026

After the first effect resolves, the play entry ends with a short count such as “1 repeat” or “2 repeats”. Checked zero through three repeats with two copies played in succession in all four recorded perspectives. The ruling test adds ice during both draws and verifies that the first installation counts and the second leaves the repeat count unchanged. The replay test checks the timing, the separate cost and payouts, and the standalone count when the play is outside the visible log.

Both seats passed all 68 emulated layouts in Simplified Chinese. Checked the recent log where visible, opened the full log, searched, expanded the play cost, followed the card link, dismissed the reader and toggled detailed mode.

Checked the short count in all 13 languages for 0, 1, 2 and 5 repeats, including Polish and Russian plural forms. Each count stayed together in the Runner’s recent log at 851×651 and full log when rotating between 320×568 and 568×320 in Chromium and WebKit. In WebKit at 320×568, the French singular used 1.5 pixels of right padding on a row without an expandable receipt. Nothing was clipped. Used local game positions. Physical devices, screen readers and live multiplayer were untested.

## Card chooser header · December 9, 2026

On a 390×844 phone, inspected Palisade at R&D while F2P was active at HQ. The reader covered part of the Corp’s servers. The rig, all three grip cards and the decision stayed visible. Tapping Manuel Lattes de Moura paid Audrey’s outstanding strength boost in one position and installed Manuel for 0₡ through Sebastião in the other. The two-Connection picker went from 592 to 437 CSS pixels tall.

On the 68 layouts above, inspected the source and ice, expanded a resolving subroutine, returned to the board, reviewed ordered payments and installed from the picker. Also checked searches, hidden targets, grouped copies, damage and scoring receipts, queued abilities, replacements and R&D ordering. Fixed wrapping on the Polish scoring receipt. Repeated the payment and install checks in all 13 languages at 320×568 and 568×320, including rotation with an open picker. Verified the identity highlight on first arrival, reopening and reduced motion.

All 332 UI tests, nine guided lessons and the browser choice sequences passed, along with the build, language and release history checks. These were emulated screens and representative games. Physical devices and screen readers remain untested.

## Shared card choices · December 9, 2026

Reviewed [the choice paths](CHOICE_AUDIT.md#where-a-player-chooses-a-card--december-9-2026) for both seats. The engine, ruling and Heist tests generated card menus naming 223 distinct source cards. For projected choices in those tests, checked that every offered copy and alternative survived grouping and that direct offers identified only visible cards on the board. All 2,574 tests, the build, release history and language checks passed.

On the 68 emulated layouts above, tested Sebastião with one and several Connections, inspection, Back, Decline, the discounted install and the grip shortcut. Rotated ordinary windows with the picker open. Retested the Russian Decline button after fixing clipping and repeated both offer sizes in all 13 languages at 320×568 and 568×320. Narrow panels can omit the thumbnail to keep the action and price legible.

Checked Audrey's direct and prepared multiplayer responses, cancellation, stale choices, reopening an outstanding payment, ordered trashing and animations with and without a Steelskin interruption. Also exercised A Teia’s required replacement, Ansel 1.0 targeting duplicate programs, hidden ice and HQ access, Anoetic Void’s two-card payment, Realloc, Simulation Reset, Harmony AR Therapy and R&D ordering. All nine guided lessons and the browser choice sequences passed at 390×844, 568×320 and 1440×900.

Browser walkthroughs used representative game positions. They leave physical devices, screen readers and other card combinations untested.

## Card reader spacing · December 9, 2026

On the 68 emulated layouts above, read F2P during Audrey’s pending grip payment. Checked the inset of both subroutine arrows, opened glossary and stat help, scrolled the rules, opened the full card, closed the reader and paid from the grip. Repeated the Strike Fund and Sebastião choices with no movement of the prompt or buttons. Checked all 13 languages at 320×568, including a wrapped title with two stat badges. Short landscape screens still need scrolling. Physical devices and screen readers remain untested.

Verified the difference between activating Audrey directly during a multiplayer response window and taking priority with **Respond** first. The first path asked for payment on the board. The second allowed cancellation in the tile picker. All nine guided lessons and the browser choice sequences passed at 390×844, 568×320 and 1440×900. The build, release history and language checks passed.

## Reading cards during a pending choice · December 9, 2026

Used sample games on all 68 emulated layouts above. Opened an unrelated card while paying Audrey v2 from the grip, answering Strike Fund or installing a Connection with Sebastião. The decision stayed in place. Paid from the board, answered Yes and No, installed and declined with one or several eligible cards, and checked Quick Play on and off. Also opened full card details, dismissed the reader, rotated ordinary touch layouts and checked keyboard focus. Heap selections and R&D order survived inspecting a card from **View board**.

Rotated English and the 12 translations through the layouts. Rechecked the install labels in every language at 320×568 and 667×320 with landscape safe areas. Short screens can require scrolling the reader or decision panel. A rapid second tap at the same spot can be ignored by the existing double-tap guard. A fresh tap paid once. Physical devices and screen readers remain untested.

All 2,571 gameplay tests, the build, release history and language checks passed. Ran all nine guided lessons and the browser choice sequences at 390×844, 568×320 and 1440×900.

## Stack searches with no legal install · December 9, 2026

In private multiplayer games on all 68 emulated layouts above, the Runner used Self-modifying Code before the Corp’s mandatory draw with no programs left in the stack. Verified the 2₡ payment, trash and private message. The Corp had no actions until the Runner chose **Shuffle only**. Checked the shuffle event and subsequent rez offer, rotation on ordinary touch layouts, keyboard, mouse, touch, safe areas and both hinge orientations.

Engine checks covered an empty grip, an unaffordable program, a free program, a prepared Corp rez and using a newly installed breaker during an encounter. Also resumed empty searches for Muse, Into the Depths, Beta Build and World Tree. Both historical World Tree memory choices reached their original outcomes after confirming the shuffle.

All 2,571 tests, the build, release history and language checks passed. Browser checks used Self-modifying Code in English in Chromium and WebKit. Physical devices and screen readers remain untested.

## Art tiles for card choices · December 9, 2026

- Rechecked the 4 px corners in all 68 emulated layouts. Inspected, selected and confirmed cards in 204 Audrey and heap choices. Checked the matching selection and inspection badges, shortcut hints and the animated corners as grip and HQ discards lift off the board.
- Exercised grip and HQ discards, direct and combined Audrey v2 payments, heap choices, Moshing, Mutual Favor and Cultivate in Chromium and WebKit across the 68 layouts above. Checked partial and locked discards, duplicate copies, one to four cards per payment, a 12-card grip, search rows and the exact submitted order of R&D. The animated browser walkthrough also passed on desktop and both phone orientations after updating it to call the current move API.
- Checked selection, inspection, reset, review, removal and confirmation with touch, keyboard and mixed input. Tested returning focus after removing a filtered card, Escape, rotation and the two hinge orientations. After adjusting copy labels and the footer, the card grid stayed in place across 195 selections in 13 languages at 320×568, 568×320 and WebKit 594×406.
- Checked 136 discard animations from full and cropped tiles. Visible cards started within 1.25 CSS px of their tiles. Kept cards returned to the hand, Runner discards landed faceup and Corp discards turned facedown. Checked reduced motion and interrupted flights. Across 204 Audrey payments, visible tiles split at their original positions and an interrupted boost animated only the copy actually trashed.
- Checked 1,224 guided moves across the 68 layouts, including safe and unsafe discards, inspecting a card, partial breaks, hints and the localized Field Guide. Completed all nine lessons in English with animation and one-click play both on and off at 1440×900, 390×844 and 568×320.
- Used emulated screens and local engine positions. Rotated through the 13 languages for the full layout runs and checked every language on narrow phones. Rechecked both physical hinge simulations without screenshots after a timeout and confirmed the segment boundaries. Successive choices at the same spot need distinct taps because the double-click guard ignores the second click. No physical devices or screen readers.

## Switching between Break all and selected subroutines · December 9, 2026

- Measured the same subroutine rows and breaker buttons before selecting, after each pick and after clearing. In 2,652 encounters with the same choices available, their positions and sizes stayed within 0.1 CSS px across all 68 emulated layouts and 13 languages. At 390×844 the three breakers against Pharos used to move down 59 px and change order. They now stay in place. Checked cost help, Clear, Escape, the disabled fire button, payment and return to normal play.
- Checked 748 additional cases, including selecting all four rows, Audrey v2, Revolver, Boomerang, click payments and one-click actions off. Selecting fewer rows can add payment options and wrap the buttons onto another row. With no full break available, choosing rows can still change the panel height.
- On narrow panels, Select all shortens to ✓ All. Rechecked four-row selections against Mycoweb across 13 languages in 12 layouts. Verified the last spacing adjustment on Ansel in both browsers, including Japanese at 1180×820.
- On a 390×844 phone, used Trash & break to trash two grip cards against Pharos and four against advanced Pharos. Checked the order of duplicate copies, the unspent card, virus counters and all three broken subroutines.
- Chromium and WebKit emulation only. Eleven language loads needed a longer timeout. The double-tap guard blocked two rapid taps after scrolling, and a fresh tap worked each time. No physical devices or screen readers.

## Break costs and Audrey v2’s grip picker · December 9, 2026

- Exercised Break all, selected subroutines, Clear and cost help with local engine positions on the 68 layouts above. Checked taps, mouse, keyboard, rotation and the fallback to ⓘ in narrow translated headings. The two-Marjanah selection panel at 390×844 fell from 241 to 216 px with the same 52 px buttons. At 568×320 it fell from 203 to 180 px.
- Checked 1,029 breaks against engine payments. Switched through all 13 languages with five offers in both selection states at every layout. Long lists of costs can scroll. Rechecked four segmented layouts in all 13 languages after keeping both cost and subroutine help within the decision pane.
- Audrey’s encounter shortcut and direct activation share the card chooser. Passed 940 cases across the 68 layouts, including all 13 languages on both orientations of the smallest phone in both browsers. Exercised inspection, cancellation, full and partial breaks, multiple grip cards, duplicate titles, insufficient resources, an intervening choice and a changed board. Checked that cancelled choices cost nothing and that manual boosts leave virus counters alone. Larger hands can scroll. Nineteen rapid taps needed a retry, eighteen just after switching encounters. Server tests cover separate replay moves, invalid plans, interruption, restart and stale submissions.
- Browser checks used Chromium and WebKit emulation with local game fixtures. Physical devices, screen readers and live multiplayer were not exercised. The build, release history, language checks and 2,569 game tests passed. Verified the served HTML, bundles and all 12 language packs after restarting port 4310.

## Inline credit sums for competing breakers · December 9, 2026

- Exercised 18 encounters on all 68 emulated layouts in Chromium and WebKit, rotating through the 13 languages. Checked selection, clearing, rotation, taps, clicks and keyboard activation. All 1,224 commands paid the expected costs and broke the selected subroutines. All 952 inline sums stayed on one line. The median button height fell from 66 to 46 px. Sixteen rapid taps needed a retry.
- Rechecked five offers, card flips and once-per-run choices after adjusting spacing. Long Korean and Russian flip instructions can wrap. Continue was reachable in all 612 cases where it appeared, with 95 requiring a scroll. Checked reachability without activating Continue. Double-digit prices passed 52 further interactions on the smallest portrait and landscape phones in every language.
- Compared ten encounters in every language at 11 sizes in both browsers. Whole buttons can wrap to an extra row when long names compete with double-digit prices. The credit split and total stay together. Browser checks included accessible labels. Physical devices and screen readers remain untested.

## Icebreaker payments and replay captions · December 9, 2026

- Compared the four Marjanah offers and recorded moves from the reported match. The saved menu fingerprints and badge prices matched. Against Palisade the strength cost stayed at 1₡ and the break cost changed from 1₡ to 2₡. Neither Ping encounter required a strength boost.
- In the table UI with local engine fixtures, checked Marjanah’s button, card badge and action in all 13 languages at all 68 layouts above. Repeated the action with Quick play off, rotating languages and checking all 13 on the smallest portrait and landscape phones. Exercised taps, clicks, keyboard activation and rotation.
- Tested full and selected breaks in 18 positions at all 68 layouts, rotating languages. Compared 1,224 commands with the engine, including duplicates, clicks, power and virus counters, trashing, flipping and once-per-run abilities. All 2,856 offers kept the card name and price legible. Three breakers took one or two rows. Five with long names took up to four. Continue was reachable in all 612 cases where it appeared, with 110 requiring a scroll. Checked card-funded credits, refunds, grip trash and a return to the stack in four more fixtures. Rechecked mixed prices at 320×568 and 568×320 in every language.
- Replayed 17 payment scenarios in every language at all 68 layouts. Checked caption and Moves text, card links, seeking, rotation and the report shortcut. Also checked five more cases at narrow widths. A long name can shorten in the replay controls. Moves shows it in full. An incomplete recording retains the original quote.
- These were Chromium and WebKit emulations. Checked accessible text in the browser. The grip trash and return to the stack were verified in the engine. Physical devices and screen readers remain untested. Browser interactions that timed out passed on retry. The full game suite passed 2,558 tests on the first run and the seven timed-out server tests on a serial rerun.

## Scores on mission and multiplayer results · December 9, 2026

Four story and lesson outcomes passed across the 68 layouts above. The breach objective hid a 0–2 score and the flatline lesson hid 0–0. The first theft lesson kept 0–2 and a points-based mission deadline kept 0–0. Both identities remained visible. Expanded each section, replayed a move, returned and collapsed the details. These checks resized existing sessions through 26 ordinary sizes in each engine and used separate sessions for the other profiles.

In a private multiplayer match ending in concession at 0–0, both seats kept their scores across all 68 layouts. Checked Victory and Defeat, both sections, the jump to a selected replay move and back, chat, one-way and mutual replay sharing, and rematch offers, withdrawal, decline and acceptance. Without permission, each seat could replay only its own view. Chromium at 382×580 timed out on the first load and passed on retry.

A 7–3 Runner win passed from both seats in both browsers at 390×844 and 1280×720. Inspected the winning agenda and replayed an earlier flag, returning to the same selection and zoom. At these sizes the initial Rematch and sharing controls fit without scrolling. On wide panels the incoming offer now puts the side and rewind warning above Accept rematch. Shorter screens can still require scrolling.

Verified the warning with the button in view on all 24 wide-panel profiles. English and the 12 translations fit on a narrow phone and desktop. One WebKit walkthrough stalled closing a tab and passed after closing the temporary browser context. These checks used emulated devices and local accounts. Physical devices and public matchmaking were not exercised.

The build, release history, language checks and all 2,565 Node tests passed. The five match boundary tests also passed on Bun. Verified the HTML, browser bundles and all 12 language packs after restarting port 4310.

## Integrated and expandable results · December 9, 2026

Skirmish, private multiplayer, puzzles, and representative wins in lessons, Second Shift and Heist prep each passed the 68 emulated layouts above. This includes every iPhone Duo size, short landscape, both hinge directions, safe areas and mixed inputs.

- Compared both seats, inspected the decisive card and selected earlier scores, steals and ordinary moves. Tried both tooltips, keyboard controls, zoom, panning, rotation, replay jumps, browser Back and Forward, final board, rematch, sharing, and the extra actions. Checked return to the same selection, zoom, section and focus. A delayed response after rewind could not replace the new branch. Entering playback during the initial download reused the pending request.
- Measured eight live winning steals on desktop, portrait and landscape in both browsers. The animation landed on the card thumbnail and did not repeat after replay. Checked Skip four times. These targeted checks followed the last changes to the phone animation size and pending replay downloads.
- Verified that expandable results fetch no stats until opened. Checked collapse, reopening, the final-move replay, lesson progression, mission dialogue and retry, raid rewards, and access restrictions in prep. Eleven outcomes including flatline, deadline, lockdown, abandonment and a Headquarters concession passed in both browsers at 390×844, 568×320 and 1366×768 and at three Chromium landscape safe areas. A staged Headquarters victory by agenda points also passed in Chromium at 390×844 and 1366×768, including the winning steal, target and debrief.
- Solved a puzzle, inspected the current attempt, jumped into playback, returned to the puzzle, watched its solution, restarted, conceded and stepped back. All 44 solution recordings had detailed totals. The 12 translations fit in both browsers at 320×568 and 568×320 in Skirmish, multiplayer and puzzles, and at 1280×720 in Skirmish and multiplayer.

Fixed an overflowing phone grid, an offset between credit lines and ticks, and campaign controls entering the right landscape inset. Five Chromium Skirmish and multiplayer timeouts, two puzzle runs and two WebKit Duo runs during a rebuild passed on retry. Chromium simulated two-finger pinch and WebKit simulated trackpad zoom. Physical devices, native Safari pinch, audio and screen readers remain untested. The walkthroughs sampled win conditions and did not cover every card-based victory.

The build, language checks and release-note validation passed. In an isolated copy, 2,556 of 2,557 Node tests passed on the first run. The telemetry timing assertion passed when both tests in that file were rerun. The 26 focused server and stats checks also passed on Node and Bun. The isolated browser bundles matched the checkout. After restarting port 4310, verified the served HTML, JavaScript, CSS and all 12 language packs.

## Agenda flags and credit zoom · December 9, 2026

Finished Skirmishes and private multiplayer matches each passed the 68 emulated layouts above, including both browsers, all iPhone Duo sizes, short landscape, hinges, safe areas and mixed inputs. Chromium at 594×406 timed out once waiting for the Replay slider and passed on retry.

- Compared both seats’ basic clicks and credit balances. Selected scores, steals on consecutive moves and ordinary moves. Checked both tooltips, rotation, keyboard selection, range zoom, wheel zoom, panning, reset, replay jumps and restored focus, selection and zoom.
- Checked two-finger pinch in Chromium and vertical touch scrolling through the chart at 320×568. Mobile WebKit used taps and mouse drags. Desktop WebKit also received simulated trackpad scale events. Physical devices, native Safari pinch and screen readers remain untested.
- Reopened private concessions with replay sharing off, retried a failed request and jumped to the opening. Checked guest concessions before turn one, replay bookmarks and reload. All 12 translations fit at 320×568 and 568×320 in both browsers.

The build, release history and language checks passed. All 2,557 game tests passed in an isolated copy after a concurrent archive test change failed in the shared checkout. Verified the local server’s HTML, JavaScript, CSS and all 12 language packs.

## Post-game scorecard · December 9, 2026

Two walkthroughs each passed all 68 emulated layouts above, including the ten ordinary iPhone Duo sizes, short landscape, both hinge directions, safe areas and both mixed-input modes.

- Finished Skirmishes covered both seats, all three tabs, the spending tooltip, credit chart selection by touch and keyboard, rotation, and jumps from the chart, winning agenda and earlier scores or steals. Checked exact replay steps, Back and Forward, restored selection and focus, dismissal and ordinary Replay.
- Reopened multiplayer concessions from Match history with neither seat sharing. Checked a simulated replay failure and Retry, own-seat requests and basic clicks, an empty agenda list and a jump to the opening.
- Additional checks covered guest Skirmish, a concession before turn one, fresh replay bookmarks and reload. All 12 translations fit at 320×568 and 568×320 in Chromium and WebKit. Desktop Chromium discarded a delayed Stats response after a rewind and left playback when the branch changed.

The [stats tests](tests/ui/matchStats.test.ts) passed on Node and Bun. The build, release history, language checks and all 2,556 game tests passed. Verified the local server’s HTML, JavaScript, CSS and 12 language packs against the checkout. Physical devices and screen readers remain untested. Incomplete recordings were checked with fixtures.

## Printed reference cards and game terms · December 9, 2026

The [language audit](TERMINOLOGY.md) links to the reference pages and lists the local names. The following walkthroughs passed on the 68 layouts above, including both browsers, all iPhone Duo sizes, short landscape, hinges, safe areas and mixed inputs.

- **Field Guide, piles and runs** · Switched through English and all 12 translations on every layout. Ran 3,808 searches covering all 120 labels in each language, both new rules phrases, Korean server expansions and German and Russian case endings. Checked six pile names and three server buttons per language. Opened 884 piles, checked hidden cards, rotated, and ran each central server across layouts.
- **Lessons** · Completed the opening lesson, rotating languages by layout. In eight additional phone and desktop cases, a lesson fixture displayed a campaign warning with Archives visible. Tapping or hovering *Archivs* and *Архивов* highlighted only Archives.
- **Actions** · Played a card in Korean, advanced in Catalan, drew in Japanese, removed a tag in Spanish and purged counters in eight languages. Checked labels, fit and resulting moves in table fixtures. One WebKit run at 382×618 showed English during a Polish pack edit. It passed on retry.
- **Puzzles and card details** · Found Change of Address and checked its goal, starting position, both hints, Unity and Aniccam ruling 581 in every language on every layout. Opened the decoder definition, revealed the solution, returned to the board, ran HQ and opened the English ruling. Also checked all three solution steps in all languages at 568×320.
- **Deck selection** · Rotated languages across layouts. Checked the full Undertow plan in the selector, selected seat and decklist, rotated where possible, and opened both linked cards.
- **What’s new** · Opened and dismissed the local build notes, rotating languages by layout. Checked the translated heading, search terms and dialog bounds. WebKit timed out waiting for the build badge at 812×320, 540×720 and 720×540. All three passed when run individually.

The build, release history, language checks and 2,548 game tests passed. A deliberately generic Spanish translation failed the check for all six named zones. The local server returned the built assets, corrected ruling and all 12 matching language packs. The checks used browser emulation and representative positions. Physical devices and every possible card interaction were untested.

## Phone click counters and Headquarters equipment · December 9, 2026

- **Player panels** · Checked both seats across the 68 layouts above and at 354×604 in both browsers. Spent clicks and credits, rotated, opened hands and discard piles, expanded the panels, read tooltips and recovered a card with Buffer Drive. Checked hidden discards and switching between mouse and touch. All 1,452 measurements kept the diamonds on one line and clear of the neighboring controls.
- **Crowded panels** · Checked five and six clicks, large hand and discard counts, and 88 credits plus 12 run credits across the same 68 layouts and two extra phone widths in both browsers. Four ordinary Runner diamonds measured about 10 pixels each at 354 pixels wide and 8 at 320. In the most crowded 320-pixel layout, individual diamonds shrank to about 4 pixels.
- **Headquarters** · Opened the selection rule, inspected equipment and Mutual Favor, cancelled and confirmed swaps, and switched between breakers and tools. Opened and dismissed the spare picker, rotated with it open, packed and changed a spare, then checked the badges against the deck and starting Support. Checked separate copies of the same installed and carried breaker, an alternate breaker and an unpinned sideboard spare.

First and repeat Heists passed all 68 layouts using staged saves. All 12 translations passed on every first-heist layout and at 320×568 and 568×320 in both browsers for repeat Heists. The Russian heading used 3 pixels of the right padding at 320 pixels in WebKit without clipping. One initial page load timed out in Chromium at 667×375. The full retry passed. Older Heist editions and physical devices were untested.

The build, release history, language checks and all 2,547 game tests passed. Verified that the local server returned the built scripts, styles and all 12 language packs.

## Multilingual card and table terms · December 8, 2026

See the [terminology audit](TERMINOLOGY.md) for per-language findings, source printings and limits. Each browser walkthrough below passed the 68 layouts above, including both engines, short landscape, the ten iPhone Duo sizes, folds, safe areas and mixed inputs.

- **Piles, Field Guide and runs** · Checked all six accessible pile names and all three central server buttons in every language on every layout. Rotated with the inspector open, checked its title and hidden cards, and started a run on the indicated server. Across layouts and an extra desktop pass, opened 897 piles, ran 1,794 searches covering all 120 labels in each language, and started 69 runs.
- **Puzzles and card details** · Switched through 13 languages to find Change of Address by localized title and inspect Unity over the hints. Checked the card, types, both lines of rules and return button. Rotated, consulted the decoder definition, closed the dialogs, ran HQ and returned to the filtered library. The final actions used one language per layout, with six additional visits for German, French and Polish.
- **Action controls** · Removed a tag in Polish, purged counters in Japanese, installed Cleaver in German and rezzed Palisade in Italian. Toggled subroutines where offered, then broke all in German. Checked caption fit, rotation, keyboard and touch, emitted commands and resulting engine states in a table fixture.
- **Lockdown** · Searched for the operation and its shorter alias in English and French. Played SYNC Rerouting in French and checked the badge and dock. The badge initially fell back to English before the pack loaded. After bundling the label, also tested with the French pack blocked at 1280×720 in both engines. The badge read Urgence. Other text that requires the pack can fall back to English.
- **Opening lesson** · Rotated through all 13 languages, one per layout. Checked the full localized HQ prompt and bounds, ran and approached HQ, stole Offworld Office and completed the lesson.

Browser coverage used emulation and representative positions. Physical devices were untested. The walkthroughs sampled card rulings, puzzles and lesson steps. The build, release history and language checks passed. All 2,547 tests passed with the real media directory and disposable PostgreSQL schemas.

## Raid results, equipment, discard piles and Simplified Chinese · December 8, 2026

Each walkthrough passed all 68 emulated layouts, including short landscape, every iPhone Duo window, both hinge directions, safe areas and both mixed inputs. No physical devices were tested.

- **Raid result** · Reopened a Test lab win with zero agenda points, confirmed the completed two-turn R&D objective, and checked that it fit in one pane. Rotated with the receipt open, expanded and collapsed deck changes, opened the final board and replay, returned to the result and continued to the next raid.
- **Headquarters** · Chose two free installs, rotated, cancelled and confirmed swaps, traded a breaker for a tool and packed a spare through Support. Confirmed the omitted names against the saved finale deck. Checked all 12 translations, an alternate breaker and an unpinned sideboard spare at 320×568 and 568×320 in both browsers. Older editions were not tested.
- **Discard piles** · Also checked 354×604 from both seats in both browsers. Opened the Heap from compact and expanded panels, rotated, read a card and returned. Checked empty Archives and that a facedown Corp discard stayed hidden from the Runner. Recovered a card with Buffer Drive and checked the highlight and count. Checked the icon in the Field Guide and opponent decklist, neighboring counters, keyboard focus and hover help. This walkthrough checked controls and labels, without comparing card art.
- **Simplified Chinese** · Compared nine terms to the [printed card sheets](data/translatedArtSources.json). Searched for 破解器, opened four puzzles, used hints, solutions and card details, approached R&D and took an extra access. All 880 changes retained their keys, numbers, placeholders and symbols. Three WebKit layouts passed on retry after waiting for focus to return to the puzzle grid.

Verified the changes in isolation while other edits were in progress. The build, release history and language checks passed. Of 2,544 tests, two media tests initially failed because the temporary checkout used a symlink for the art. All six file-serving tests passed with the art in place.

## Learning to play from both seats · December 8, 2026

Completed all nine lessons and verified 9 of 9 on all 68 layouts above, including every iPhone Duo size, short landscape, folds, safe areas and mixed inputs. Used Chromium and WebKit with guest sessions and signed-in mixed-input runs. The [scripted walkthrough](tests/audit/lessonSequences.mjs) passed with normal and reduced motion in Chromium at 1440 × 900, 390 × 844 and 568 × 320.

- Started with both endings of the 5–5 example. Ran HQ as the first decision of a new lesson, checked the agenda preview, used the gold instruction and opened the opposing hand. Switched seats, checked the Runner’s view of two facedown cards and scored Offworld Office. Tested the second Palisade and the last tag with the answer hidden, then showed and hid **Hint**.
- Tried discarding both copies of a required program and corrected the selection. Inspected both mismatched breakers. Let both of Tithe’s subroutines fire, broke either one alone and broke both. Checked the resulting cards and credits, undo and rewind. The network tests also restart the server halfway through a break and rewind the first theft.
- Tried both answers to Conduit. Started turn 2 with 4 clicks and no credits, let Whitespace end a run, used **Retry this encounter** and finished all three R&D visits. On a separate 390 × 844 Chromium run, declined the counter and followed the advice for an ordinary run. Checked the two starter games through the first independent score and theft, then used automated moves over the game connection to reach the results and verified 9 of 9 in the browser.
- Fixed WebKit collapsing the row that holds Cleaver. Rechecked the first three lessons on all 15 wide, hinged and mixed-input configurations, including opening and dismissing **Lesson goal** where space permits. Five rapid Chromium touch runs stalled when installing Unity at 594 × 368, 594 × 406, 568 × 320, 820 × 1180 and 667 × 320 with safe areas. They passed with half a second between taps. Rapid follow-up taps after a break or retry sometimes needed a second press. Checked the card explanation across rotation. All browser checks used emulation in English. Physical devices and comprehension with new players remain untested.

## Solid card actions, copy numbers and guided basic actions · December 8, 2026

Ran separate walkthroughs for card actions, copy numbers, guided basic actions and the Field Guide across all 68 layouts above. These included both browsers, all iPhone Duo sizes, short landscape phones, hinges, safe areas and both mixed-input settings. Devices were emulated. WebKit used taps and mouse drags for touch layouts.

- Played cards and opened choices from both hands, inspected and dragged cards, used Leech and broke ice with Propeller and Revolver. Checked the prices, menu arrows, keyboard shortcuts and individual counters. Checked when numbers appear on a stack with a single playable copy, while inspecting and paying from Cezve, ordering Daily Casts triggers and selecting a Leech.
- Completed the scripted portions of all nine [lessons](tests/audit/lessonSequences.mjs) in Chromium at 390×844, 568×320 and 1440×900, with normal and reduced motion. The walkthrough now uses the current game API and checks that only the taught basic action is available. The course has eight basic action steps, all for the Runner, with no scripted purge.
- Checked the highlighted control, balances, keyboard focus, clicks and lesson progression. In isolated matches in both browsers, reloaded a lesson, rotated, took over in Free play and drew a card. Removed both tags using a tap and U. Both click counters animated the first spend with the same duration and delay. Checked that the server recorded the costs and returned the next instruction.
- Checked button and instruction fit for all eight steps in 13 languages at five sizes (520 cases). Long instructions can scroll above the buttons. Searched the updated Field Guide topics, opened definitions and checked the translated button names in 48 additional phone layouts.

All 2,544 game tests passed. Release history, the language checks and the build passed. The restarted local server served the new JavaScript and CSS byte for byte.

## Tag and purge shortcuts and duplicate cards · December 8, 2026

Ran separate walkthroughs for the shortcuts and the tighter Runner stacks in both seats across the 68 Chromium and WebKit layouts above. These included short landscape phones, every Duo size, both hinge orientations, safe areas and mixed input. All devices were emulated. WebKit used the mouse for drags and taps for touch controls.

- Used U and P, remapped keys, saved bindings that already used those letters, and numbered actions. Checked the shortcut editor, run totals, insufficient clicks or credits, a purge that has an effect at zero, and one with no effect.
- Activated separate Leech copies by number, counter and card face. Checked the full action on a back copy when the front one was spent. Inspected cards, lifted them with focus or the mouse, toggled stacking and dragged from the middle copy to reorder or cancel. Reordering from either seat sent no game command.
- Checked copy numbers, custom shortcut labels, ability markers and single- and double-digit counters. At 568×320 three Propellers and three Leeches fit in one row, reducing the rig height from 202 to 104 CSS pixels. Three Leeches used 125 pixels of width at 390×844, down from 151, and 159 at 1440×900, down from 202.

All 2,544 game tests passed with the gameplay audit enabled. Release history, the language checks and the build passed. The restarted server served the built JavaScript and CSS byte for byte.

## Joined action controls and keyboard shortcuts · December 8, 2026

Tested the full player cards and Joined buttons across the 68 layouts above in Chromium and WebKit. All ten iPhone Duo sizes, both hinge directions, safe areas, mixed pointers and short landscape phones were emulated. No physical devices were tested.

- Used default and remapped Gain and Draw, numbered actions, arrow navigation, Enter and Space. Checked that focus stays on a reusable button, returns to the decision after the last tag or card, and stays put if the player has already moved elsewhere.
- Tried rapid taps on either side of the Gain/Draw divider and a second tap where the last tag disappeared. Checked touch and mouse highlighting and the captions for an empty deck, insufficient credits and insufficient clicks.
- Used the shortcut editor, its cancel path and the hints overlay. Selected and cleared subroutines, used Leech, broke with Revolver, rezzed, continued or let subroutines fire. Repeated the shortcut checks with temporary credits and tags. Read-only totals took no actions. Eleven extra layouts covered a choice of two breakers, a single remaining counter and Quick play off.
- Checked caption and badge fit in 390 cases across all 13 languages at 320×568, 568×320, 390×844, 768×1024 and 1440×900. A wider credit column kept the Italian run ticket clear at 102 credits plus 11 run credits.

Both pointer types also resumed hover when the mouse moved within a button after a tap. All 2,544 game tests passed with the gameplay audit enabled. Release history, the language checks and the build passed. The restarted server served the new JavaScript and CSS byte for byte.

## Basic actions and click feedback · December 8, 2026

Compared full player panels against pile shortcuts in seven game states across the 68 emulated layouts above. Keeping the original stats gave the playmat one extra CSS pixel of height in 51 layouts and left it unchanged in 17. No layout lost width or needed more scrolling. The larger player cards on desktop fit inside the existing sidebar.

- Exercised gaining credits, drawing (including bonus draws), clearing a tag, purging, shortcuts, inspection and runs from both seats. Checked insufficient credits and clicks, an empty deck, an oversized hand, a purge that triggers at zero and a purge with no effect in Match. Rechecked the lower pane on horizontal folds and measured the safe areas in the full app shell.
- All 68 Chromium and WebKit layouts passed with both normal and reduced motion. Rapid spends, refunds, turn refresh and a three-click purge updated both sets of diamonds together. Each effect had only one receipt and transfer. Starting a run spent one click. Returning to the action row did not repeat the spend.
- With the original player panels restored, all 68 layouts passed a second walkthrough. Both players could inspect the hand, deck and discard without spending a click. Actions and a full Propeller break kept both sets of counts in sync. The run readouts were inert.
- Repeated taps at the old tag position never drew an unwanted card in Chromium or WebKit on a small phone, a landscape phone or a desktop. The row animated with normal motion and settled immediately with reduced motion.
- Selected and cleared a subroutine, used Leech, broke with Revolver and continued at 568×320, 667×375, 812×320 and both 594px Duo heights. Also checked Chromium at 667×320 with safe areas. All 11 layouts fit the two-subroutine encounter including Continue. Longer decisions can still scroll.
- Checked all 13 languages in four states at 320×568, 568×320, 768×1024 and 1440×900. The basic buttons and readouts fit all 208 cases including a large balance with extra run credits.

The shared checkout passed 2,541 of 2,542 tests on the first run with the gameplay audit enabled. One rewind returned different action keys. That test passed in isolation and again with all 12 recording tests. All 58 focused board and shortcut tests passed after restoring the full panels. Release history and all 12 translation packs passed. A build read a language pack mid-edit and passed on retry. The restarted server served the new scripts and styles byte for byte. No physical devices were tested.

## Live rig reordering, encounter controls and deck picker · December 8, 2026

All walkthroughs passed the 68 emulated layouts above, including all ten Duo sizes, short landscape, both hinge directions, safe areas and mixed input. Chromium used touch drags on touch layouts. WebKit used taps and mouse drags. No physical devices were tested.

- Reordered from both seats with normal and reduced motion. Checked the positions of neighboring cards before release, reversing direction mid-slide, holding still, cancellation, drops outside the rig, wrapped rows, stacks, facedown cards, edge scrolling and keyboard moves. Leech stayed unspent during reordering and Conduit could still start a run.
- Played and inspected cards in both hands, installed by dragging and checked direct and reviewed actions on Propeller. Hover, long press, copy numbers and badge fit passed.
- Four encounter walkthroughs covered quick abilities, manual review, full and selected breaks, three simultaneous breakers, clearing selections and rotating during review. All 216 translated encounter states fit. A Chromium tap timeout at 844×390 with safe areas and a WebKit account request warning at 594×406 passed on isolated reruns.
- Checked choosing and expanding decks, long names, filters, Workshop and the signed-in room. Three Chromium timeouts passed on retry. The final focused picker sweep passed without retries. All 13 language settings fit in seven phone and browser combinations.

All 2,529 tests passed in the shared checkout with the gameplay audit enabled. Release history, language checks and the build passed. The restarted local server served the rebuilt JavaScript and CSS byte for byte.

## Rig arrangement and run actions · December 8, 2026

The table walkthroughs used real engine positions and isolated browser sessions. Each passed the 68 emulated layouts above, including all iPhone Duo sizes, short landscape, safe areas, hinges, folds and both mixed-input configurations.

- From both seats, moved cards and stacks within groups and across wrapped rows with grouping off. Checked switching layouts, a reload and a new match, inspection, Alt + arrows, cancellation, edge scrolling, copy numbers and a dense facedown rig. Dragging Leech sent no move. Dragging Conduit to R&D still started a run. Repeated with normal and reduced motion.
- Used Leech on the board and in the panel, checked strength and price after each counter, inspected without spending, rotated during review, and let the remaining subroutines fire. Broke Karunā with Revolver from both controls, including selected rows, a last counter, an empty breaker and Quick play off. Checked taking a credit and drawing with the jump to servers visible. Repeated after tightening the short landscape layout.
- Checked Endurance, Audrey v2 and hosted Botulus with full and selected breaks, insufficient counters and manual choices. Exercised Coalescence, Hyperbaric, Banner, Pelangi, Madani, Vladisibirsk City Grid, Beatriz Friere Gonzalez and Matryoshka, including repeat use, hosting, choosing targets and subtypes, starting a run and reviewing with Quick play off. See the [run interaction review](RUN_INTERACTIONS.md).
- Chromium exercised touch dragging and switching between touch and mouse. WebKit used taps and mouse drags. No physical devices were tested. Botulus used the encounter controls and the Vladisibirsk position had one legal recipient.

All 2,521 tests passed with the gameplay audit and four workers. TypeScript and 24 focused tests also passed on the staged sources in isolation. Release history, all 12 language packs and the local build passed. The server on port 4310 served the rebuilt JavaScript and CSS byte for byte.

## Runner rig, icebreakers and deck selection · December 8, 2026

All four walkthroughs passed the 68 emulated layouts above in Chromium and WebKit, including every Duo size, short landscape, safe areas, folds, hinges and both mixed-input cases. No physical devices were tested.

- **Table.** Checked a rig of 11 cards, breaker ordering, duplicate inspection, facedown grouping, hosted cards, rotation during inspection, both seats’ totals, taking credits and drawing. Exercised mouse hover, keyboard activation, taps and switching input devices. At 1280×720 all 11 installs fit in two rows. On phones the board scrolls vertically.
- **Encounters.** Used live engine positions with the table harness. Broke Pharos in full and by selected row with Propeller, paid for a manual boost, tried insufficient counters, broke Karunā with Hantu, used the board shortcut on Palisade and checked a credit-only breaker. Checked Quick play off and on. Rewind and Timing used a disposable local match. The final matrix passed after waiting for the opening decision to settle and separating successive test encounters to avoid double taps.
- **Decks.** Separate guest and signed-in runs covered workshop navigation, creating a deck from the toolbar and library, choosing either side, finding cards, paging, searching and filtering, and using decks with or without expanded details. Checked authored plans and generated counts, card links, identity art, deck inspection, rotation, reload, browser history, faction changes and AI decks.
- **Rooms.** Checked sign-in and recovery, formats, viewer permissions, invites, joining, readiness, decklists, chat and replay sharing. WebKit rotation exposed a collapsed sharing control. Sizing seats and the Ready row to the room pane fixed it in both directions. Also tapped both replay sharing states in all 12 translations at 320×568 in each browser. See the [interface copy review](UX_COPY_AUDIT.md).

All 2,515 automated tests passed with the gameplay audit enabled and four workers. The release history, language and engine checks and local build passed. The build covered 859 rulings with five documented exceptions and none missing.

## Trace delivery and queue dashboards · December 9, 2026

The five definitions passed the directory publisher, its 13 tests and the deployed home provisioner’s validator. All 138 panel targets ran against their production Prometheus sources. The 94 chart targets also ran over six hours. Some panels had no data for archive occupancy before the queue split, rare failures or the prior-day storage sample. Both Tempo searches in Commands returned a request. No dashboards or infrastructure were changed in production during validation.

Local Prometheus checks covered 52 cases for delivery status, backlog, unknown age, stale and failed polls, scrape loss, overlapping limits and older pullers. Twenty queue checks covered shared and split queues, sparse windows, release filtering, occupancy and slow move counts. At 10:35 PST the new dashboard showed a budget wait without a reason. At 10:40 it showed the fetch limit. The age series was unavailable until the backlog cleared. During the 15 minutes ending at 11:14 PST, the game sent 53 traces and the mini acknowledged 674 spans in 45 batches. One source read failed. No export issues, budget waits, batch losses or individual span losses were observed.

Local Grafana 13.3.2 served the five definitions with synthetic data. Checked Traces and the queue panels, section toggles, legends, the Health timeline and navigation to and from all four other dashboards across the 68 emulated layouts. Links retained the time range. Checked lag, missing limiter details, failed polls, stale status, absent data and recovery. Shortened the stat titles after a desktop preview clipped one. Some longer chart titles still truncate at 320 pixels. Rapid navigation hit WebKit’s history update limit. Paced retries passed, including Back, Forward, reload and a fresh tab. Grafana emitted nonfatal ResizeObserver warnings. No physical devices were tested. The game checks, release catalog and local server restart on port 4310 passed.

## Histogram accuracy and archive reads · December 8, 2026

All 341 server tests and 13 dashboard publisher tests passed. The OTLP tests covered empty histogram streams, the first real duration and reconstruction work across cached, incremental and cold reads. A local Bun → OpenTelemetry Collector → Prometheus 3.16 replay of 379 ms and 12.5 ms history calls produced two samples, a 195.75 ms mean, one above 250 ms and no p95. Seven PromQL fixtures covered empty and sparse windows, the 20-sample cutoff, resets, slow counts and mixed bucket layouts. With all label combinations and 38 infrastructure samples, a mixed rollout used 5,937 of 6,000 samples. Two new replicas used 5,086.

All 100 panel queries ran against production Prometheus. A local Grafana 13.3.2 instance served the revised dashboards. Commands, Service health and Gameplay passed the 68 emulated Chromium and WebKit layouts above, including short landscape and all Duo sizes. Checks covered the release and operation filters, table sorting, legends, expandable rows and the new reconstruction panels. Three Chromium cases needed retries. At 812×320, scrolling the row header clear of Grafana's sticky navigation made the tap work. WebKit still reported Grafana's ResizeObserver warning. Long-term panels were checked separately in both engines with an aligned range. No physical devices were tested.

## Test runtime · December 8, 2026

Compared `4b1fbca5` with the same game code and the revised tests on a 14-core Mac. The table shows median wall time over three passing runs per version. Node 25.6.1 ran isolated files concurrently against local Bun servers and PostgreSQL. Bun 1.4.4 ran the three release suites with `--isolate`. These are local timings. Machine load varied substantially, especially for concurrent server tests.

| Suite | Before | After | Passing cases after |
| --- | ---: | ---: | ---: |
| Node full suite | 52.66 s | 43.80 s | 2,510 |
| Bun rules, Heist and AI | 10.10 s | 9.78 s | 1,761 |
| Bun recovery | 10.74 s | 9.11 s | 131 |
| Bun server subset | 2.00 s | 2.18 s | 34 |

Node runs ranged from 46–78 s before and 36–65 s after. Median user plus system CPU time fell from 337 s to 259 s. The unchanged Bun server subset illustrates run-to-run variation. For repeat measurements, see [the profiling commands](README.md) and compare individual cases as well as file times.

- **Worker startup.** With four workers, the same 135 engine and AI files took 13.2 s without Node’s compile cache, 10.6 s with an empty cache and 9.5 s on reuse. Workers still isolate mutations and run the projection audits. The UI tests reuse each translator within a file and still check every locale.
- **Accounts and multiplayer.** Split the 18 account tests and 16 network tests by behavior. Combined public origin checks and used signed peers in place of nine unrelated password signups. Kept real credential checks, socket expiry and replica races. Restart and rewind tests exercise private choices before and after a handoff, including an old offer, an accepted break and a new branch. The playback test checks each database write and each seat’s recording. Its separate long history crosses both pagination limits.
- **Recovery.** Kept all 580 frozen inputs, including 694 playable paths with 1,599 answers. Reuse the opening for the first answer and the board and checksum already produced on restore. The two Warehouse runs cover different failures. One forks from each of 167 historical positions. The other chains today’s writer and reader against the original choices and board digests.
- **Search and Heist.** Both seats still compare sampled worlds and decisions after private swaps. Search uses one challenger and tests the five-of-six support boundary. Headquarters tests skip unrelated raids. The guard test checks all 1,440 deals and projects both seats for each of 240 distinct layouts. Median Bun file times fell from 808 to 408 ms for expert search and from 404 to 181 ms for Corp Heist.
- **Separate checks.** The 26 s log audit checked 44,182 consecutive decisions in 176 games and all four perspectives. Keep it separate from the rule fixtures because receipts and privacy depend on the complete sequence. All 57 deployment and 13 monitoring tests passed. The slowest Python check exercised sparse Git checkout and revision verification.

## Test cleanup · December 8, 2026

Reviewed the 289 TypeScript test files, 10 Python test files, recovery fixtures and standalone audits. Kept separate cases where changing the seat, timing, recording format or order of operations changes what a player can do or see. The build still requires a passing named test or a recorded exception for each ruling.

| Area | What changed |
| --- | --- |
| Rules, AI and puzzles | Shared card setup and decision handling. Temporary cards are removed after the test. AI cases use the deciding seat’s view, and puzzle solutions use action fields for yes, decline, steal and leave. |
| Story, Heist and formats | Kept deck legality checks with the rules and formats. Checked scouting against the actual opening board in the existing progression test. |
| Server and recovery | Combined session limits, revocation and log refresh checks. Removed a test of a retired storage setting and stopped creating unrelated puzzle saves to obtain a seat. Kept all 580 frozen recovery inputs. |
| Table and replay | Combined duplicate payment, break and install scenarios. Replay fixtures use the boards under test. Translation checks share the catalogs and inspect each face’s title and rules together. |
| Deployment and monitoring | Combined overlapping registry failure checks. Kept digest verification, secret handling, retry budgets and all dashboard publication checks. |

Retired seven [historical Python walkthroughs](#historical-browser-checks). A disposable Chromium session confirmed that the campaign controls, guest multiplayer and install labels they relied on have changed. The [responsive runner](tests/audit/responsive.mjs) and focused tests cover parts of those flows. When changing them, still check both campaign endings, keyboard selection and discard after reload, drag-and-drop replacement, and two signed-in players chatting through a rewind, replay and rematch.

- The full Node suite passed 2,508 tests across 286 files, down from 2,520. Both runs covered the same 859 ruling IDs. The build reported five existing exceptions and no missing rulings. Bun passed 1,762 rules and AI tests, 131 recovery tests and 34 server tests. Python passed 57 deployment and 13 monitoring tests.
- The [omission audits](CARD_AUDIT.md#reproduce-the-checks) now preserve subroutine identity across restores and track Front Company’s run restriction. The first sweeps missed one rez cost and two modifiers. Corrected how the audit removes a rez cost and tightened the existing Bloop, Bravado and Kompromat assertions. Reran the affected tests on Node and Bun and the affected omissions individually. Across those runs, removing any of the 985 tracked effects or 320 modifiers caused a named assertion to fail. This checks at least one outcome per property.
- The log audit passed 176 games and 44,182 decisions across four perspectives. Static checks, all 12 language packs, release history and the build with staged media passed. Verified health, both bundles, rulings and WebSocket hello on port 4310. No UI changes or full responsive walkthrough.

## Four Grafana dashboards · December 8, 2026

- Validated Service health, Commands and recovery, PostgreSQL and Gameplay and AI with the directory publisher, all 13 publisher tests and the deployed provisioner’s validator. Grafana 13.3.2 served matching definitions locally. Checked all 97 panel queries against the production raw and long-term Prometheus sources read-only. Operation histograms and the prior day’s live-row baseline were still unavailable. All queries returned synthetic data locally. The PostgreSQL charts, table, summary and timeline passed 104 fixture checks.
- Walked all four dashboards in all 68 emulated layouts above, including short landscape phones and all Duo sizes. Checked the release and operation filters, legend toggles, table sorting, sections and panel bounds. Chromium and WebKit followed all 12 directed links with the time range intact and passed rotation, Back, Forward and reload. The long-term row showed its empty state in the layout matrix. Both browsers separately rendered its four charts with an aligned five-minute sample.
- Chromium 1280×720 passed in isolation after a timeout during parallel testing. WebKit reload passed after waiting for the destination to render. Grafana emitted ResizeObserver warnings. No physical devices tested.
- The build, static checks, language checks and release-note validation passed. Verified health, assets and WebSocket hello after restarting the local game on 4310. No production changes.

## Grafana dashboard navigation · December 8, 2026

- Both dashboard validators and all five publisher tests passed. Grafana 13.3.2 served the exact candidate definitions locally. The default views now contain 25 panel queries for Service health and eight for Gameplay and AI, down from 61 and 23 respectively.
- All 87 panel queries executed against their production Prometheus sources in read-only checks. Operation histograms and yesterday’s live-row baseline were unavailable there. All 87 returned data in local synthetic checks. Verified 64 storage chart cases and eight table cases including stale, missing and failed probes, disk resizing and shrinking data.
- Exercised both dashboards across all 68 emulated layouts above, including every Duo and short landscape size. Checked panel bounds, section toggles, sorting, legend selection, release selection and filtering operations down to history and back to all. A Chromium 568×320 tap to dismiss the filter reached the dashboard link. The retry passed with keyboard dismissal. Checked rotation, links, time ranges and Back and Forward in both browsers. Grafana emitted ResizeObserver warnings. No physical devices tested.
- Build, static checks, all 12 language packs and release-note validation passed. Restarted the local game on 4310 and verified health, browser assets and WebSocket hello. No production changes.

## PostgreSQL storage from the home probe · December 8, 2026

- Verified the dashboard queries against raw production Prometheus. The fresh sample covered 16 tables and their TOAST heaps. The 24-hour live-data series had no baseline yet. All 64 synthetic Prometheus checks passed, including missing, stale and failed probes, shrinking live data and disk resizes.
- Grafana 13.3.2 passed all 68 emulated layouts above with synthetic data, including short landscape phones, every Duo layout, folds, safe areas and mixed inputs. Checked panel bounds, legends, isolation and restoration by tap, mouse and keyboard, and WebKit rotation. Grafana emitted four ResizeObserver warnings. No physical device checks.
- The build, static checks, 18 telemetry, schema and replica tests, release-note validation, five publisher tests and both dashboard validators passed. The restarted server on port 4310 returned a healthy response and served the built index. No production changes.

## Archive worker startup · December 9, 2026

The first history request on release 207 spent 390 of 632 ms before its database transaction started. A second request waited 408 ms behind it on the archive queue. The [server](server.ts) now waits for the [worker](server/archiveWorker.ts) to open its read-only connection before listening. The existing proxy readiness probe checks `/healthz`.

Compared `e9555d85` with the startup change on Bun 1.4.4 and local PostgreSQL. Each fresh process served a signed player, a starter solo game and its opening log. In ten alternating pairs, median time from process start to listening increased from 361 to 512 ms. Median first log latency fell from 134 to 18 ms. A busier run measured 192 to 34 ms. The first log was faster in all 20 pairs. The change moves initialization ahead of traffic. It does not populate any match caches. PostgreSQL showed one archive connection at readiness and after the first read.

All 354 server tests passed against the packaged sources, along with 22 focused Bun tests, the static and language checks, the build and release history validation. The [worker failure tests](tests/server/archiveQueue.test.ts) cover failed startup and replacement during play. Separate local probes rejected an unavailable database in 138 ms and an unresponsive worker in 15.01 s. The restarted local server returned the current assets and WebSocket version and rejected an unavailable table.

## Position checksums · December 9, 2026

Storage stays on v3. The split format tested in `3ee2acdf` added 18–19% to compressed payloads. Median cold full-log latency fell from 40 to 34 ms and from 80 to 62 ms on the two local fixtures, without a consistent improvement in move p95. The prototype was removed. Existing tables need no migration.

Compared four stable JSON libraries on Bun 1.4.4. All reproduced the original bytes and SHA-256 digests of the 642 positions from the starter and Worlds fixtures. All four defaults failed a separate case with integer keys. Custom comparators restored v3 ordering in `safe-stable-stringify` 3.0.1, `fast-json-stable-stringify` 2.1.0 and `json-stable-stringify` 1.3.0. `fast-stable-stringify` 1.0.0 has no comparator option.

Repeated the fastest compatible library against the current code. Each pass created a fresh reader and hashed the same reconstructed positions in order. The table shows median thread CPU for serialization and SHA-256 over all six execution orders after two warm-ups. It excludes decompression, applying deltas, projection and database work.

| Encoder | 221 positions | 421 positions |
| --- | ---: | ---: |
| [Archive reader](server/positionJSON.ts), reusing unchanged JSON | 20.51 ms | 35.56 ms |
| [Writer](stableJSON.ts), independent positions | 58.12 ms | 120.03 ms |
| [safe-stable-stringify](https://github.com/BridgeAR/safe-stable-stringify), v3 key order | 61.58 ms | 127.30 ms |

The small difference between independent encoders varied under host load. Reusing the text of unchanged objects saved most of the CPU. In a separate comparison, native serialization of already sorted trees still took 29 and 70 ms including hashing, versus 22 and 44 ms with the archive reader.

### Frame compression

Loaded the same 642 moves into separate tables with the step columns and a 24-character match ID. Local PostgreSQL 14.17 and production 16.16 both use 8 KiB pages and PGLZ by default. Table size includes [TOAST](https://www.postgresql.org/docs/16/storage-toast.html) and excludes the primary key index. The last column counts the frame text returned by a SELECT, excluding protocol overhead. PostgreSQL returns hex for `bytea` in text mode.

| Frame representation | Rows compressed by PostgreSQL | Table size | Result bytes |
| --- | ---: | ---: | ---: |
| Current zlib in `bytea` | 0 | 624 KiB | 1,005,568 |
| JSON in `text` | 208 | 960 KiB | 1,119,552 |
| `jsonb` | 409 | 1,232 KiB | 1,243,293 |

All checksums survived the round trip, even though `jsonb` reordered fields in every frame. LZ4 and lowering the TOAST target to 512 bytes each increased table size on these fixtures. A read-only production check found zero additional TOAST compressions across 126,139 retained zlib frames. Mean frame length was 895 bytes and p95 was 1,549 bytes.

On Bun, level 6 deflate cost 33–35 µs per position and inflate cost 9–10 µs, averaged across each branch. Level 1 saved about 19 µs per write and 3 µs per read but grew the frames by 29–31%. These are medians of 41 alternating passes after eight warm-ups using buffers only. No database or format changes were made.

The build, static and language checks, release history validation, 130 focused Bun tests and 113 focused Node tests passed. The restarted local server served matching assets and a current WebSocket version and rejected an unavailable table.

## Refreshing an open log after history · December 9, 2026

Compared with `9164165b` using two Bun 1.4.4 servers and local PostgreSQL. On the same branch and seat, open the recent log 80 decisions behind the head, open the current rewind picker, then refresh the log at the head. All three response digests matched in 40 pairs per fixture. The refreshed log also matched a fresh read. The [playback test](tests/server/playback.test.ts) checks that neither an 80-step gap nor a three-step overlap rereads any frames already verified by the transcript.

| WebSocket log refresh | Median, ms | p95, ms |
| --- | ---: | ---: |
| 220 decisions | 36.34 → 7.12 | 135.49 → 37.88 |
| 420 decisions | 20.58 → 7.27 | 71.83 → 18.09 |

The two clients synchronized each request and alternated which started first. The revised refresh was faster in 78 of 80 pairs. Host contention inflated the first run’s timings. In the quieter second run, medians fell from 21.53 to 5.64 ms and from 19.29 to 6.44 ms. To reproduce the frame counts and reader timings, run `./with-bun ./postgres run bun bench/rewindHistory.ts 5` in `game/` and look for `log catches up after picker`. This direct benchmark excludes the socket and worker handoff.

Both direct fixtures went from one query and 80 expanded positions to zero of each. Digests for both replay formats, history and logs matched. In separate paired socket checks of cold recent, repeated and full pages, responses also matched. Heavy host load made the timing differences for those three cases inconclusive.

A separate check blocked an archive query in a disposable local schema, closed the requesting socket, then cancelled the query. Both the worker and inline reader reported a database error on the command trace without including the request ID.

With the scorecard changes from `5ea644ee` included, all 2,557 Node tests passed, along with the build, static checks and release-note validation. The archive refactor also passed 38 focused Bun tests in isolation. Port 4310 served matching assets and a current WebSocket version and rejected an unavailable table.

## Verified replay reads in Bun · December 9, 2026

Compared with `df0f0cf7` using [the two archive fixtures](bench/archiveFixture.ts) on Bun 1.4.4. A separate small-heap worker for each build read identical compressed rows in memory. Two passes reversed fixture and operation order and alternated builds. Each pass used three warmups and 12 measured rounds per perspective. Replay medians pool 72 pairs per recording across Corp, Runner and omniscient views. The percentage is the median CPU saving per pair. Reply time includes JSON, gzip and base64. Verification uses a separate traced run. All times are milliseconds.

| Recording | Replay worker CPU | CPU saved | Reply elapsed | Verification elapsed |
| --- | --- | --- | --- | --- |
| Starter, 221 positions | 43.38 → 32.17 | 26.8% | 50.97 → 37.86 | 15.64 → 12.77 |
| Worlds, 421 positions | 95.26 → 62.34 | 34.6% | 114.32 → 73.06 | 41.27 → 30.50 |

These are synthetic prefixes. The benchmark supplies the authorized branch and times the production reader. Host contention varied. Worker CPU ends before compression. The raw tapes, gzip replies and logs matched. Every expanded size matched native UTF-8 JSON. Traces counted all 221 or 421 projected replay positions and 65 checks on each cold recent page. Cold page CPU changed from 16.32 to 15.56 ms and 24.98 to 21.83 ms. Each fixture was faster in 18 of 24 pairs.

For a separate PostgreSQL comparison, run `REWIND_BENCH_SAMPLES=1 ./with-bun ./postgres run bun bench/rewindHistory.ts 5` in `game/`. Two runs per build in opposite orders returned identical digests on Starter. Median cold playback fell from 41.33 to 33.46 ms. Cold recent logs took 15.39 and 15.49 ms, cached logs 0.03 ms on both, and recent logs after rewind 15.85 and 17.20 ms. The PostgreSQL run includes cooperative pauses and excludes socket delivery.

Keeping encoding buffers on all 64 history cursors increased retained heap from 45 to 75 MiB. Keeping only the four most recently used projections reduced it to 27 MiB. At 16 recent pages, retained heap fell from 7.52 to 5.01 MiB. These are differences before and after clearing caches with forced GC on independent Worlds copies. Alternating up to four advancing readers had similar CPU costs to baseline. Strict rotation through five added about 0.4 ms per advance to rebuild the evicted projection. Each still expanded one step.

The [database test](tests/server/playback.test.ts) changes one card's visibility mask on the mandatory draw. Installing the card erases the discrepancy on the next step. Both readers rejected the replay despite valid checksums on every subsequent step. The [writer tests](tests/engine/playbackBoard.test.ts) cover both 32 MiB limits and independent live views. Passed 2,589 game tests, 167 focused Bun tests, the build, release and language checks, and the Chromium result and replay walkthrough with mouse and touch primary. Production latency and physical devices were outside this check.

## Cold expansion and logs after rewind · December 9, 2026

On release 204 between 11:28 and 12:03 PST, nine of sixteen cold log reads started within 300 ms of a rewind. Each skipped the timeline query but still expanded 18–142 positions. Median expansion took 152 ms, including 131 ms of worker CPU. The frame query took a median 3 ms. The traces omit match identifiers, so timing alone cannot pair requests definitively.

Compared with `28eb808d` using the same scripts, Bun 1.4.4 and local PostgreSQL. Run these from `game/`. Set `ARCHIVE_BENCH_WORLDS=1` for the longer match. Both fixtures are deterministic. For individual measurements set `REWIND_BENCH_SAMPLES=1` and `ARCHIVE_BENCH_SAMPLES=1`.

```sh
./with-bun ./postgres run bun bench/rewindHistory.ts 5
for mode in recent full rewind; do
  ./with-bun ./postgres run node --experimental-strip-types bench/archiveQueue.ts 20 "$mode"
done
```

### WebSocket reads

The Node client timed the Bun worker through a local WebSocket. The cold recent and full runs each paired 40 reads per build with moves on another socket, after two warmups per process. Run order was baseline, revised, revised, baseline. Recent pages contain 64 decisions and the preceding board. Full pages here include the opening. The cached case repeats the recent read.

| Match and request | Median, ms | p95, ms |
| --- | ---: | ---: |
| 220 decisions, recent | 31.11 → 19.96 | 37.99 → 22.40 |
| 220 decisions, full | 66.08 → 49.43 | 86.72 → 59.55 |
| 220 decisions, cached | 1.95 → 1.73 | 2.38 → 2.22 |
| 420 decisions, recent | 37.52 → 28.76 | 47.43 → 33.80 |
| 420 decisions, full | 135.48 → 98.26 | 154.76 → 123.40 |
| 420 decisions, cached | 1.75 → 1.76 | 2.49 → 3.67 |

All competing moves finished before the cold log reply. Move p95 fell by 0.7–1.0 ms during recent reads and rose by 2.2–2.7 ms during full reads. Idle move p95 also rose by 2.3–2.6 ms in the full runs. Median steady process RSS rose by 2–12 MiB across cases. These runs show no consistent move latency or memory savings.

In `rewind` mode each pair opens a cold picker, rewinds one decision, then reads the same seat's recent log. The rewind write runs between the timed reads. In separate processes run one build at a time, log medians improved but picker p95 rose from 66 to 138 ms and 159 to 386 ms during heavy host load. To control for this variation, a local coordinator started corresponding requests on two servers within 0.19 ms of each other. All 40 paired responses per fixture matched, and both reads were faster in every pair.

| Concurrent comparison | Median, ms | p95, ms |
| --- | ---: | ---: |
| 220 decisions, picker | 49.63 → 31.25 | 56.62 → 36.66 |
| 220 decisions, log after rewind | 27.73 → 3.57 | 29.50 → 5.87 |
| 420 decisions, picker | 107.90 → 64.05 | 119.23 → 73.39 |
| 420 decisions, log after rewind | 34.03 → 3.53 | 38.66 → 5.57 |

A second comparison alternated which build handled each request first, waiting for it to finish before starting the other. The revised picker was faster in 79 of 80 pairs and the log in all 80. Responses matched for both deck fixtures in both comparisons.

### Where the reader saved work

The direct Bun benchmark pooled ten samples per fixture and build. Median full-log thread CPU fell from 59.6 to 35.6 ms on the starter decks and from 121.5 to 73.4 ms on the Worlds decks. It still folded 221 and 421 deltas. Unchanged subtrees reuse audience-filtered fields, board validation and cleaned messages. The checksum covers the original position, including unknown fields. Smaller canonical strings can be reused without copying the entire engine at each level.

After opening the picker and rewinding 12 decisions, the same seat's recent page needed zero frame reads, down from 209 and 409. Median reader time fell from 24.84 to 1.29 ms and from 32.08 to 1.56 ms. The next picker after four moves expanded just four new positions. The page matched a fresh read, and history, log and both replay formats produced matching digests across builds.

An isolated Bun heap check cleared only the 96 picker positions, kept the other caches alive and forced collection before and after. Across seven fresh readers per fixture, the median retained heap attributable to those positions was 3.00 and 2.11 MiB respectively. The [shared limit](monitoring/README.md#history-and-log-reconstruction) measures canonical JSON size. It does not cap total process memory.

All 2,557 game tests passed with four concurrent Node test processes, along with 32 focused Bun tests, the build, static and language checks and release-note validation. The local server on port 4310 returned matching HTML, JavaScript, CSS, manifest and WebSocket version and rejected an unavailable table. No player controls or layouts changed.

## Archive expansion and timeline reads · December 9, 2026

Compared with `6cc3ab00` on local PostgreSQL and Bun 1.4.4. Run `./with-bun ./postgres run bun bench/rewindHistory.ts 10` in `game/` with the same script on both builds. Set `REWIND_BENCH_SAMPLES=1` for raw samples. Both builds used the 220-decision fixture, one warm-up per process and baseline, revised, revised, baseline order. Medians pool 20 rounds per build and 80 one-move advances. This benchmark calls the readers directly with tracing and cooperative pauses. It excludes socket dispatch, authorization and wire encoding. All three response digests matched, including both replay formats after excluding the build stamp.

| Request | Median elapsed, ms | Median thread CPU, ms | Median timeline rows |
| --- | ---: | ---: | ---: |
| Cold picker | 67.52 → 49.81 | 65.48 → 48.13 | 221 → 221 |
| Warm picker | 0.687 → 0.107 | 0.336 → 0.100 | 221 → 0 |
| Cold recent log | 32.60 → 25.84 | 30.48 → 24.56 | 221 → 221 |
| Repeat recent log | 0.736 → 0.024 | 0.510 → 0.020 | 221 → 0 |
| Cold full log | 80.06 → 59.35 | 75.78 → 57.23 | 221 → 221 |
| Cold captions | 71.22 → 50.41 | 67.00 → 48.31 | 221 → 221 |
| Repeat captions | 0.028 → 0.039 | 0.024 → 0.032 | 0 → 0 |
| Cold playback | 131.96 → 60.47 | 126.93 → 58.04 | 221 → 221 |
| Cold legacy replay | 197.66 → 62.34 | 190.40 → 58.02 | 221 → 221 |
| Recent log after rewind | 31.50 → 25.29 | 30.22 → 24.20 | 209 → 0 |
| Advancing recent log | 1.56 → 1.18 | 1.22 → 0.970 | 223.5 → 1 |
| Picker after new moves | 11.80 → 10.17 | 10.09 → 9.79 | 225 → 4 |

The old full log spent 69.88 ms expanding frames, 2.90 ms fetching them and 0.26 ms fetching timeline metadata. Local CPU profiling of 221 positions found about 28–31 ms in checksum verification. Reusing the canonical JSON of unchanged subtrees reduced verification to about 14 ms in isolation. SHA-256 still covers the entire requested position. Replays also avoid projecting other seats. New expansion spans include building the output and now cover modern playback.

Cold reads still fold all 221 deltas. For the full log, frame retrieval fell to 1.69 ms. The shared timeline now joins the decision index even for logs, increasing cold metadata time to 0.56 ms. Repeated pages skip both queries. Advancing one move reads one link and one frame. After a fork, the picker needed four new links but still folded 213 frames to rebuild its base. The rewind write took 13.98 → 12.36 ms, including 9.45 → 8.79 ms of synchronous engine recovery. Its recovery algorithm is unchanged.

Both fixtures run `ANALYZE` before timing. Without statistics on fresh tables, PostgreSQL scanned 220 decisions 221 times. On a production read-only plan, one new link required one lookup in each existing primary key and nine buffer hits. The full range returned 213 links and touched 121 buffers. This plan check did not run the new application in production.

The last two local runs had substantial stalls. Full-log p95 rose from 303 to 382 ms in the direct benchmark. The slowest revised read took 836 ms elapsed and 158 ms of thread CPU. Treat these small-sample tail measurements cautiously.

### WebSocket comparison with the worker enabled

The [queue benchmark](bench/archiveQueue.ts) compared both builds on a Bun server with a local OTLP collector and PostgreSQL. Repeated the four-process comparison in reverse order. Per build, 160 pairs of identical moves competed with cold full-log reads on another socket. A separate 1,200 requests reopened the cached 64-step page. See the [worker benchmark](#archive-worker--december-9-2026) for the timing and memory definitions.

| Measurement | Before | After |
| --- | ---: | ---: |
| Full log median / p95 (ms) | 82.48 / 477.14 | 67.32 / 100.94 |
| Cached page median / p95 (ms) | 2.82 / 20.95 | 1.28 / 10.54 |
| Idle move p95 (ms) | 19.68 | 11.84 |
| Competing move p95 (ms) | 21.54 | 12.08 |
| Extra time per paired move, median / p95 (ms) | −0.02 / 3.41 | 0.14 / 4.79 |
| Main thread timer delay p95 (ms) | 7.67 | 4.14 |
| Steady RSS, median across runs (MiB) | 152.38 | 150.54 |
| Highest RSS observed (MiB) | 198.28 | 204.13 |

Every move finished before the competing read. Idle latency varied considerably between runs. In the reverse comparison alone, competing move p95 was 12.44 → 11.49 ms and paired overhead p95 was 2.57 → 4.56 ms. The results support faster archive reads with similar steady memory. They do not establish an improvement to move p95. Direct and initial WebSocket timings preceded small type, seat-check and oversized-cache cleanups. The reverse WebSocket run included those changes.

The local collector received 150 revised worker log traces with CPU, reconstruction and encoding. The final checkout reproduced all three benchmark digests. All 352 server tests, 52 focused Bun tests, five fallback checks, the build, static checks and release-note validation passed. The local server on port 4310 returned the matching version and manifest and rejected a request for an unavailable match. The browser bundle was unchanged.

## Archive worker · December 9, 2026

Compared the cooperative queue in `e594f936` with one persistent Bun 1.4.4 archive worker, using the same two [queue workloads](bench/archiveQueue.ts) and local PostgreSQL. Reuse the commands below for recent and full reads. On the new build `GAME_ARCHIVE_WORKER=0` runs the same reader inline. To include telemetry, point both OTLP endpoints at a local collector. Set `ARCHIVE_BENCH_SAMPLES=1` for individual measurements.

With telemetry enabled, each build ran twice per workload in baseline, worker, worker, baseline order. Each process discarded two warm-ups and timed 40 pairs of identical moves on idle and competing tables. Results pool 80 pairs per build and workload. The extra time is calculated for each move before taking percentiles. Event-loop delay is the largest overshoot of a 2 ms main-thread timer within each cold read. RSS includes all threads. The steady measure samples the second half of each run and the peak comes from the process high-water mark.

| Metric | Recent page, queue → worker | Full log, queue → worker |
| --- | ---: | ---: |
| Idle move p95 (ms) | 9.21 → 8.82 | 8.65 → 9.05 |
| Competing move p95 (ms) | 13.82 → 10.79 | 14.97 → 10.76 |
| Extra move time, median (ms) | 5.14 → 0.11 | 5.95 → 0.02 |
| Extra move time, p95 (ms) | 8.16 → 2.95 | 10.48 → 3.30 |
| Event-loop delay p95 (ms) | 5.29 → 2.19 | 6.63 → 2.43 |
| Cold read p95 (ms) | 42.70 → 47.31 | 104.06 → 88.75 |
| First read, median of two starts (ms) | 53 → 110 | 111 → 164 |
| Steady RSS, median (MiB) | 151 → 154 | 167 → 165 |
| Peak RSS, median (MiB) | 165 → 160 | 175 → 181 |

Repeating a recent page immediately after a cold read took 2.11 → 2.28 ms at the median and 2.75 → 6.51 ms at p95. All moves finished before the competing read on both builds. A separate run without telemetry also removed about 6 ms of median contention on both workloads, but recent-page move p95 increased as host load rose. Earlier runs saw 14–23 MiB more steady RSS. The worker shares CPU and memory with the main thread. Same-socket ordering still applies.

To check warm reads alone, run `./with-bun ./postgres run node --experimental-strip-types bench/archiveQueue.ts 300 cached`. Two further comparisons with telemetry enabled used 20 warm-ups per process and 1,200 measured reads per build. Pooled median and p95 were 1.78 and 8.28 ms inline, 1.64 and 7.18 ms with the worker. In the quieter second comparison p95 was 2.48 → 2.64 ms. Neither a consistent cache regression nor a cache speedup was evident.

The local collector received metrics from both builds. All 58 exported worker log traces included the executor, worker CPU, reconstruction and encoding. The bounded exporter sampled or dropped traffic during the burst. Latencies above use all WebSocket replies. No production worker measurements are available yet.

Pre-worker production metrics over six hours ending at 10:20 PST on December 9 attributed 302 of 306 commands over 250 ms to archive reads. The game peaked at a 311 MiB working set against a 1 GiB limit. AI selection averaged 1.17 ms over 7,705 decisions. Engine recovery hit cache on 99.4% of calls. Among the preceding 18 hours of retained traces, 36 of 39 restores over 100 ms were rewinds. Trace sampling favors rewinds. Keep mutation and engine ownership together and measure the synchronous recovery separately before considering a second worker.

All 350 server tests passed on rerun after an HTTP guest test encountered a broken pipe. The 55 focused Bun tests and four fallback checks passed, including worker loss, ordering, access revocation and trace parentage. The staged-media build, static checks and release catalog check passed. The restarted local server returned the matching version and served an archive request. The browser build hash was unchanged.

## Log reuse and concurrent gameplay · December 9, 2026

Local comparison with `a76e467d` using Bun 1.4.4 and PostgreSQL 14.17. Run from `game/` with the same benchmark scripts on both builds.

```sh
./with-bun ./postgres run bun bench/rewindHistory.ts 7
./with-bun ./postgres run node --experimental-strip-types bench/archiveQueue.ts 40 recent
./with-bun ./postgres run node --experimental-strip-types bench/archiveQueue.ts 40 full
```

The first benchmark reads a deterministic 220-decision recording, rewinds to 208 and plays four more decisions. Each build ran twice in baseline, revised, revised, baseline order with one warm-up per run. Medians cover 14 rounds and 56 advancing reads per build. Every normalized response digest matched (`33d2fcf5fb23fea43b4f928b58ed576aa375ecb85542c56c810ba41dff317a39`).

| Log read | Before (ms) | After (ms) | Positions expanded |
| --- | ---: | ---: | --- |
| Repeat recent page | 36.77 | 0.74 | 221 → 0 |
| Advance one decision | 32.65 | 1.42 | 210–213 → 1 |
| First recent page | 36.78 | 30.17 | 221 on both |
| Recent page after rewind | 31.26 | 30.25 | 209 on both |

Cold timings varied. An earlier comparison measured 30.32 and 30.27 ms for the first page. Expect the largest reconstruction savings on repeated and advancing reads.

The second benchmark runs a Bun server with a Node test client. It alternates identical legal moves on idle and competing tables, waiting until a third socket's cold log read reaches PostgreSQL. Each scenario measures 40 pairs after two warm-ups. Values are WebSocket round trips in milliseconds. The recent page returns 64 positions and the full page returns 221.

| Competing read | Idle move p95 | Competing move p95 | Log median |
| --- | ---: | ---: | ---: |
| Recent page | 6.54 → 6.77 | 40.22 → 14.18 | 32.18 → 36.86 |
| Full page | 7.12 → 6.90 | 88.92 → 13.57 | 79.74 → 85.76 |

The move finished first in 0 of 80 baseline trials and 80 of 80 revised trials. A second revised run on the busy laptop also finished moves first in all 80 trials, but idle/competing p95 rose to 78.74/135.61 ms for recent pages and 41.02/51.56 ms for full pages. Same-socket commands still wait in order. CPU, memory, PostgreSQL and reply encoding remain shared resources.

All 348 server regressions and 53 focused Bun tests passed, including a blocked database read, independent write, socket ordering, revoked session, rollback and trace attribution. Static checks, release-note validation, four dashboard definitions and 13 publisher tests passed. Local Grafana and Prometheus with synthetic old and new releases passed 68 Chromium/WebKit layouts for the changed queue panels, including short landscape and Duo. Six nonfatal ResizeObserver warnings occurred. No physical devices or production rollout were tested.

## Rewind history and log performance · December 8, 2026

The [benchmark](bench/rewindHistory.ts) plays a deterministic 220-decision Skirmish, rewinds to decision 208 and plays four more moves. From `game/`, run `./with-bun ./postgres run bun bench/rewindHistory.ts 7`. It creates a temporary schema inside a transaction and rolls it back. Each round uses a fresh match store. Fixture generation, AI decisions and result comparisons are outside the timers.

Local medians in milliseconds with Bun 1.4.4 and PostgreSQL 14.17. Each version ran twice, in baseline, optimized, optimized, baseline order. Each run discarded one warm-up and measured seven rounds. The baseline used the same recording code as `7245f63d` and the same benchmark script.

| Server operation | Before | After | Speedup |
| --- | ---: | ---: | ---: |
| Open rewind picker with an empty cache | 179.40 | 68.57 | 2.62× |
| Reopen unchanged picker | 1.20 | 0.74 | 1.61× |
| Load recent log with an empty cache | 76.46 | 30.98 | 2.47× |
| Apply rewind | 13.36 | 13.64 | 0.98× |
| Load recent log after rewind | 75.93 | 30.19 | 2.52× |
| Load earlier log pages | 128.69 | 49.71 | 2.59× |
| Reopen picker after four new decisions | 171.54 | 11.71 | 14.66× |

All four runs returned the same SHA-256 digest of the normalized picker and log responses, `1801766ef139639d0d293599fa4a3d1820bc3029c92b333377ae395e440b1867`. Each round also checked the fork against a fresh reader. The unchanged picker and rewind write serve as controls. Their small timing differences can come from run-to-run variation. These measurements exclude network and queue delays. Check the [production operation metrics](monitoring/README.md#websocket-commands-by-operation) after rollout to assess player impact.

All 2,520 tests passed with isolated PostgreSQL, including two missed rewinds, private draws, log cutoffs, recording replacement, corrupted positions and telemetry export. The staged-media build, `npm run check`, 12 translations, append-only release check, both dashboard definitions and five publisher tests passed. The restarted server on port 4310 returned matching assets, manifest, WebSocket version and release notes. The game UI and wire format were unchanged, so the responsive browser matrix was not rerun.

## PostgreSQL storage monitoring · December 8, 2026

- The build, static checks, 18 telemetry, schema and replica tests, dashboard validator, five publisher tests and infrastructure provisioner checks passed. The restarted game on port 4310 served the built index and returned a healthy response.
- A temporary PostgreSQL 14 cluster with synthetic TOAST data verified allocation without the optional function, live and reusable estimates with a sample operator wrapper, restricted runtime access, smaller live estimates after replacing large frames, and a schema-only dump and restore. Production PostgreSQL 16 still needs the operator setup and live verification.
- Grafana 13.3.2 and Prometheus 3.16.0 returned expected synthetic values for all ten storage and backup queries across two replicas and a day of history. All 68 emulated layouts passed in Chromium and WebKit, including short landscape, every Duo size, folds, safe areas and mixed inputs. Checked panel bounds, legend isolation and restoration, keyboard input and a separate WebKit rotation. Four startup cases needed retries and Grafana emitted seven ResizeObserver warnings. No physical device checks.

## Completed message migration · December 8, 2026

After release 197 was ready and the previous replica had drained, the converter updated 223 production matches, including 1,995 retained frames, 751 rewind labels and 55 results. No match was stale or blocked. Games continued during the scan. Verification found zero remaining changes across 634 matches and 50,004 retained frames. All 604 eligible games passed the save preflight. The number that would refresh a choice menu was 143 in both checks. The production proxy returned HTTP 200 and both containers stayed ready.

The local repair recovered the Mayfly choice from the Runner’s sole matching install option. The recorded result was a pending memory decision before payment. The message migration then updated 39 local matches, including 215 frames, 29 labels and 35 results. The repeat preview was clean across 74 matches. All 64 eligible games passed. Both migrations had verified private backups of the three affected tables.

With the historical server readers removed, all 3,000 local frames verified, 222 logs loaded and 222 exports reopened in the file importer. The server dependency graph excludes the historical phrase maps, English parsers and frozen vocabulary. The full suite passed 2,518 tests. The build, release history and 12 language packs passed.

The replay fixture passed all 68 emulated layouts in Chromium and WebKit, including mixed inputs. It exercised file import, navigation, log links, card inspection and switching between German and English. One Chromium test server at 951×585 read an incomplete manifest during the build and passed on retry. The walkthrough used synthetic replies and emulated devices.

## Card identity, replay schema and message migration · December 8, 2026

Chromium and WebKit walkthroughs passed all 68 emulated layouts above. They included short landscape phones, every Duo size, both hinge orientations, safe areas and mixed inputs.

- Rotated English and all 12 translations across layouts. Opened What’s new, inspected legal and invalid deck budgets including unlimited influence, read raid warnings, revealed puzzle hints and solutions, inspected linked cards and watched the solutions win.
- Imported a Japanese replay with an Eye for an Eye payment. Checked Afterimage as an agenda, upgrade and program, derezzed Capacitor and the reverse face of Gemilang. Opened previews by pointer or touch, inspected details and checked viewport bounds. One WebKit account request warning at 385×571 cleared on retry.
- Imported a gzip file and simulated a newer server reply. Changed language, inspected the card, navigated moves and opened the log. Downloaded JSON and gzip and checked that both kept the played design and excluded unknown fields. Three early taps timed out before layout settled. Both complete runs passed after waiting for layout.

These checks used local components, recordings and controlled replies. They covered representative interactions. They did not exercise every animation or live multiplayer transition, physical devices or native-speaker review.

A read-only production snapshot at 22:10 UTC contained 619 matches, 48,693 retained positions and 1,396 pruned positions. Preview and apply in temporary local tables agreed on 220 matches, 1,907 frames, 751 rewind labels and 55 results. A repeat preview had zero changes, stale matches or blockers. All 1,857 seat and omniscient exports encoded, and 45,787 playable positions reopened. The 3,077 choices refreshed by this build also refreshed before conversion. No caption key or print was missing. Pinned forks and concurrent edits were covered by [migration tests in release 197](https://github.com/PenguinToast/trace-seven/blob/44aefa2ecf4d0253bcf3e6ee4476621378c5bca8/game/tests/server/migrateMessages.test.ts).

The full suite passed 2,522 tests. The gameplay audit covered 44,182 decisions and 176,728 projections in 176 games. The separate development database preview found one old Mayfly install with only a display caption. The converter refuses to invent move facts. All 64 eligible local games passed the save preflight. Neither database was migrated.

## Translated decisions, rules and replays · December 8, 2026

Walkthroughs in Chromium and WebKit covered all 68 emulated layouts above, including both mixed-input profiles, short landscape, hinges, safe areas and all iPhone Duo sizes. The numeric and board checks distributed the 12 packs across layouts. German and Japanese examples exercised ambiguous titles and missing translations.

- Blocked the German download, checked False Lead’s current English threshold, then retried. Checked deck import ambiguity, literal pasted text, budget warnings and the inspector. Compared Japanese Afterimage labels and links for the constructed card, Heist upgrade and agenda.
- Selected cards for Moshing, Simulation Reset and Longevity Serum. Checked costs, raid warnings, opening and result screens, lesson emphasis, both hands and draw order, score areas, seat resources and priority controls. Six tooltip checks passed on retry after scrolling settled and focus returned.
- Switched languages, followed links from hints and replay captions, sought moves and opened the log. Checked both German cards named Gesamtbild, ambiguous prose and an older server’s literal prompt. Used mouse, keyboard and touch, including a second tap to dismiss a highlight.
- Checked linked and unlinked bug reports, live and replay positions, room creation errors, language changes with an error visible, retained input and resubmission.
- Checked structured captions and literal fallback wording in rewind and discard dialogs with simulated replies.
- Against isolated live servers, rejected an illegal deck, retried Ready, jumped to unread chat with literal braces and dollar signs, opened What’s new across rotation and imported an invalid replay. All 68 passed after waiting for the account request to finish before reloading in WebKit.

The board walkthroughs used engine views and controlled fixtures for commands and outcomes. Report and room creation checks used the client with a simulated WebSocket peer. WebKit holds were simulated. No physical devices or native-speaker review were available. Each walkthrough covered representative cards and languages.

The read-only local save preflight checked 64 eligible games. In 43, reopening at least one decision would refresh its choices. The remaining 21 were unchanged. None were blocked. No stored positions were rewritten.

## Match log recovery after reconnecting · December 8, 2026

- Compared both migration previews on the same isolated PostgreSQL copy. The revised migration recovered 7,778 more positions. Checksums for the original matches and steps stayed identical. No match was blocked. The remaining gaps were different projected boards or moves without a matching choice. On synthetic data a partial apply and repeat previews reported the same outstanding mismatch and exit status. A second apply wrote zero frames.
- The complete-game audit passed across 174 decks, 176 games and 613 grouped breaks. The refund check compares the amount, side and breaker copy with the caption following a full break. The 2,499 tests, staged-media build, static checks, all 12 language packs and the release catalog validator passed.
- Both player walkthroughs passed all 68 [responsive configurations](#responsive-ui-checks) in emulated Chromium and WebKit, including short landscape phones, every iPhone Duo size, display overrides and mixed input. Checked both seats after reload, private draws, individual expansion, detailed mode, search, inspection, rotation, opponent recaps, replay seeks and the separate Bukhgalter refund after a split payment. What’s new passed all 68 after retrying WebKit at 1440×900 and 1920×1080. No physical devices were tested.
- Interrupted a public spectator’s socket during either the recent or older history request. Simulated an older replica returning captions for the earlier steps. All 68 configurations passed after fixing the test to choose the interruption point independently of the initial browser viewport. The viewer retried after rejoining and showed one Nico Campaign payout with both balances.
- A synthetic 1,101-position match with repeated silent steps returned 64 steps in the first response. The cold read visited all 1,101 frames. The two earlier pages read 1,024 and 13 frames respectively, without rereading the first page of that prefix. Verified health, HTML, script and stylesheet hashes, WebSocket versions and the Match log release note after restarting port 4310.

## Release notes across skipped builds · December 8, 2026

- Verified that builds 193–195 can be skipped and 196 publishes all pending highlights once. The 13 initialization tests passed in Node and Bun, including concurrent replicas, transaction failure and retry, rollback, migration from legacy IDs and ten maintenance builds. A separate database check confirmed that a reused legacy slug cannot suppress a new catalog entry.
- The staged-media build, static checks, 12 language packs and 58 deployment tests passed. A shallow, sparse Git fixture rejected a removed entry on both the initial push and a retry, then accepted the restored list. Verified health, page, script, stylesheet, manifest, WebSocket versions and the latest local highlight on port 4310.
- All 68 [responsive configurations](#responsive-ui-checks) passed in emulated Chromium and WebKit, including every iPhone Duo layout, short landscape phones, safe areas, folds and mixed input. Used simulated build histories on the game socket for guests and signed-in players across English and all translations. Checked empty and unread states, maintenance builds, rollback, Refresh, earlier highlights and their build numbers, scrolling, rotation, keyboard focus and dismissal. A tap on Earlier builds timed out at 382×580 in Chromium and passed on retry. No physical devices were tested.

## Skipped production builds · December 8, 2026

- Builds 193–195 failed before deployment because the release image lacked `policyRoll.ts`. The production ledger ended at 192. In disposable PostgreSQL, simulated build 196 showed seven highlights followed by 192 and 191. Restarting preserved the entry. Reusing 191’s ID produced a build stamp with empty notes.
- The staged-media build, static checks, 12 language packs and 56 deployment tests passed. Reconstructed the Dockerfile’s release and integration files locally and ran the PostgreSQL suites with Node 22 and Bun 1.4.4. All 337 Node and 32 Bun tests passed. The Linux image itself was not built locally.
- What’s new passed all 68 [responsive configurations](#responsive-ui-checks) in emulated Chromium and WebKit, including short landscape phones, every iPhone Duo size and mixed input. Checked guest and signed-in views, all translations across the runs, read state, scrolling, rotation, dismissal and keyboard focus. Retried ten layouts on the isolated seven-highlight build after a concurrent replay edit. No physical devices were tested.
- Restarted port 4310 with the isolated build and verified health, the page, script, stylesheet, manifest, WebSocket versions and all seven highlights.

## Match log ownership checks

Run `npm run audit:log` in `game/` to play two deterministic rounds with every Runner deck from the library and Worlds lists. The audit rotates compatible opponents and deals extra games for any Corp lists it missed. The production image build runs the same command. A failure during a move names the deal, step and perspective. To try another reproducible set of deals, use `npm run audit:log -- recheck-december` or choose another seed name. The same coverage checks apply to every set.

- [Complete games](tests/audit/logGames.ts) check the Corp, Runner, spectator and omniscient projections after every decision. Each perspective must exercise every board event, board detail and resource kind. A separate decision from the Leapfrog puzzle covers Pelangi changing an ice subtype, which the seeded opponents do not use. The audit reconciles balances and payment sources, checks private draws, compares compact and full log placement, and seeks backward through each omniscient replay to verify visible detail placement and break summaries.
- With consecutive views, the [credit audit](tests/audit/creditAudit.ts) checks gains and losses in both directions. Every announced amount needs a matching ledger entry, and every public change needs the right side, sign, amount, source and position. All visible bank balances reconcile against deposits, withdrawals, payments and credits cleared when cards leave play. The check uses the copy when it can identify one and title totals otherwise. Install, rez, play, click and run deposits are checked against the triggering action. Tags, bad publicity and run credit grants must match their announcements in order.
- The [payment audit](tests/audit/paymentAudit.ts) checks selected prices, funding accounts and allocation order against actions, events and structured messages. A rule with an included cost must identify its result before finishing. Manual and automatic breaks that resolve immediately keep their debit. A suspended rule can publish its payment before the outcome, as with a target choice or the Corp’s trace bid. The [board audit](tests/audit/boardAudit.ts) checks individual details against events before the UI folds them into captions.
- [Rules tests](tests/auditGameplay.ts) run the [ownership checks](tests/audit/receiptChecks.ts) on each projection they exercise during `npm test` and `npm run build`. New projections must include structured captions, a log count, a parent for each ice instruction and either a parent or an explicit standalone reason for each resource change. These tests can deliberately skip steps and edit balances. An inferred difference must stay separate. Fresh consecutive positions in the full-game audit must account for the entire pool, tag and bad publicity change.
- [Payment cases](tests/engine/resourceChanges.test.ts) assert specific parents for identical costs, split funding, interrupts, hidden access and separate refunds. [Log cases](tests/ui/logReceipts.test.ts) pin the corresponding player-visible grouping. Add a focused case when a new interaction can attach a valid amount to the wrong action.

### Match log definitions · December 12, 2026

- Both seats passed the 68 emulated [responsive configurations](#responsive-ui-checks), including short landscape, every iPhone Duo layout and both mixed-input modes. Checked the full log, recent list on 23 layouts and the recap on the other 45. Tapped terms, servers, click costs and amounts in captions and expanded prices. Checked hover, focus, Escape, second taps, card inspection, search, rotation and reload. Opening help left the row’s disclosure state intact. An open definition kept the recap on screen past its timer.
- French, German and Traditional Chinese spot checks covered definitions, the recap and opening the full log. The glossary uses the English source to distinguish translated terms and leaves ambiguous phrases alone. Physical devices and screen readers were not tested.
- Two Chromium retaps needed a retry at 382×580 and 1114×720. Playwright scrolled the term between taps, dismissing the definition before the second tap reopened it. Both layouts passed 50 rapid tap pairs at fixed coordinates and another 100 pairs targeting the button. Scrolling the log still closes help.
- All 18 Chromium payment scenarios passed. The walkthrough selects payment sources by their accessible card names and gives consecutive phone taps on Pay and Jack out time to register as separate gestures.
- The build, release history, all 12 language packs, 41 focused glossary and log tests and the log audit across 176 games passed.

### Match log symbols · December 12, 2026

- All 2,893 tests, the build, release history and 12 language packs passed. Verified both browser assets, health and the game version on the restarted local server.
- Both seats passed all 68 emulated [responsive configurations](#responsive-ui-checks) in English. Opened the full log from the recent list or mobile recap, expanded and collapsed a free rez, inspected its ice and source, toggled detailed mode, searched by amount and card, rotated with search active, reloaded and reopened. Checked credit, click, tag, agenda point and bad publicity counts. Repeated seven layouts per seat after a concurrent rebuild.
- Checked native tooltip titles and accessible names, including the signed discount and the leading click cost. Verified mouse hover in Chromium and WebKit. Small-screen checks also covered French and Traditional Chinese. Browser tooltips require hover. Physical devices and screen readers were not tested.
- All 18 Chromium payment scenarios passed across phone portrait, short landscape and desktop. One fast tap after payment needed a fresh tap when the movement controls ignored a double tap. The log audit passed 176 games and 42,759 decisions across four perspectives.

### Granted plays, direct accesses and price accounting · December 11, 2026

- All 2,885 tests passed with four workers after one account test timed out at default concurrency. All 71 local saves opened. The 54 puzzles, 12 language packs, release history and build passed. Verified health, both browser assets and the game version on the restarted local server.
- The log audit passed 176 games and 42,759 decisions across four perspectives. It runs the same history projection as the UI and compares it with the board’s price receipts, including steps the UI would skip. Each price must balance and appear once under the original action and seat. [Pricing cases](tests/engine/priceDetails.test.ts) cover private adjustments, a missing discount at zero and a host discount combined with a granted discount.
- A signed-in Runner in English passed all 68 emulated layouts in the [responsive matrix](#responsive-ui-checks), including short landscape, every iPhone Duo size and both mixed-input modes. Inspected and searched for the source and target of a granted play with a repeat count and a direct access. Checked the recent log where visible, rotated touch windows with search active, reloaded and reopened the log. Chromium at 768 × 1024 passed on retry after the live log replaced a link during inspection. Other perspectives and languages had automated checks. Physical devices and screen readers were not tested.

### Public effects and prices · December 11, 2026

- All 2,881 tests, 54 puzzles, 12 language packs, release history and the build passed. All 71 local saves opened. The log audit passed 176 games and 42,759 decisions across all four perspectives. It checks that each price appears once on its own action and that the signed adjustments reconcile with the amount paid. The [recovery notes](REPLAY.md) explain the one updated Warehouse expectation.
- A signed-in Runner in English passed all 68 emulated layouts in the [responsive matrix](#responsive-ui-checks), including short landscape, every iPhone Duo size, hinges, safe areas and mixed input. Opened and closed the log, expanded and collapsed a free rez, inspected its ice and agenda, the discount, a run redirect and an extra access. Searched for the agenda and cost, rotated touch windows with the search active, reloaded and reopened the log, and checked recent entries where visible. Repeated the mouse-primary mixed-input walkthrough on the final build. Other languages and perspectives had automated checks. Physical devices and screen readers were not tested.
- Verified health, both browser assets, the game version and the new release entry on the restarted local server.

### Retiring the log migration · December 8, 2026

- The final production rebuild recovered the remaining 3,202 unresolved positions in 195 games. Readback and a repeat comparison verified all 19,932 retained positions in those games. The earlier rehearsal counts below predate that rebuild.
- Removed the one-time reconstruction and comparison rules. The default audit passed on 44,182 decisions across all four perspectives. The [log tests](tests/ui/logReceipts.test.ts) also check that the audit rejects legacy payment and ice owners, missing structured captions and a missing log count.
- The [cache test](tests/server/recordingEpoch.test.ts) changes an opening at the same revision, reads it from a warm replica, plays the next move and compares a cold read. Older file imports and cold restores still use the recorded facts.

### Stored credits, missed updates and replay seats · December 8, 2026

- The default audit covered 44,182 decisions and 613 grouped breaks. The `recheck-december` deals covered 46,352 decisions and 588 grouped breaks. Each run used 174 decks in 176 games and exercised all event, detail and resource categories from all four perspectives. The replay check alternates which seat is nearest between games.
- The balance check found Side Hustle’s detached opening credit. The install and run now own their respective deposits. Two Side Hustles resolving after an ordering prompt keep each standalone deposit before its payout. Cybersand Harvester clears its bank on trash, while Nico Campaign withdraws before it empties. Focused cases distinguish immediate manual breaks, interrupted target selection, psi bids and traces.
- Five walkthroughs passed all 68 [responsive configurations](#responsive-ui-checks) each in emulated Chromium and WebKit. Checked draw inspection after flipping and seeking in both directions, rotation, both Side Hustle sequences and the latest highlight across all 12 translations. Used real engine frames with simulated missed delivery and history recovery. The 45 hidden-log layouts kept the unread dot without showing a partial break. On all layouts the recovered log showed the full four-credit break and separate two-credit refund. No physical devices or live network failures were tested.
- A second browser run reported a WebKit account request error during navigation at 669×902. The log assertions passed. That size passed again in isolation. All 68 configurations then passed after the walkthrough waited for requests to settle before navigating.
- All 2,518 tests, the staged-media build, release catalog, schema, type and translation checks passed. Verified health, HTML, bundled script and stylesheet hashes and the WebSocket versions on port 4310.
- The final migration preview used a fresh, read-only copy of 576 matches with 42,334 retained positions. It would upgrade 35,406 positions and write 37,498 frames including rebased deltas. There were 6,833 board mismatches, 67 decisions with no matching choice and 28 preference changes with no action. No matches were blocked. Including run-triggered deposits increased the number of verified links across perspectives from 56,397 to 57,726 on the same copy. Both previews left the match and frame checksums unchanged. Neither was applied.

### Explicit payment references · December 8, 2026

- The audit passed for 174 decks in 176 games plus the Pelangi decision. It checked 44,182 decisions, 176,728 viewer projections, 231,290 details and 613 grouped breaks. All four views exercised 27 event kinds, 8 board detail kinds and 5 resource kinds.
- [Gain and counter tests](tests/engine/gainAudit.test.ts), [payment tests](tests/engine/paymentAudit.test.ts) and [board tests](tests/ui/boardAudit.test.ts) deliberately move, remove, duplicate and reorder entries. They rebuild the summary from corrupted data so agreement between the summary and a faulty ledger cannot hide a misplaced gain. Afterimage also exercises unrelated public and private announcements around the result.
- All 2,511 tests passed on a full rerun with disposable PostgreSQL after a guest authentication test hit a broken pipe. Type, schema, language and staged-media build checks passed. Verified health, HTML, script, stylesheet and WebSocket versions after restarting port 4310. The replay schema and UI are unchanged. No production data was modified.

### Replay projection and migration · December 8, 2026

- The complete-game audit passed for 174 decks in 176 games, with 44,182 decisions, 176,728 projections, 231,290 details and 613 grouped breaks. Together with the separate Pelangi decision, all four views exercised 27 event kinds, 8 board detail kinds and 5 resource kinds. The audit rejected swapped and combined Nico Campaign payouts. Afterimage’s cost stayed with the bypass across The Twinning’s counter gain.
- Checked v3 archives, downloads and cold restores from the earlier build and a writer with a new optional field. A historical pair of Nico Campaign payouts regained distinct parents. The historical Bukhgalter break kept four paid credits and a separate two-credit refund. A mismatch in the spectator view prevented attribution in all four views.
- Rehearsed the [one-time migration](https://github.com/PenguinToast/trace-seven/blob/2cd867e1df308e879787bb5585b5c4148876eeb3/game/server/migrateReceipts.ts) with disposable PostgreSQL. A real four-frame game written by `88801730` recovered the basic credit link in all three recorded views. The second run proposed zero writes. Tested warm caches, the next move, pinned and cleared branches, a damaged fork, competing writers and a child that stays eligible for retry after its parent changes.
- Six walkthroughs passed all 68 emulated configurations each in Chromium and WebKit after timeout retries. Covered short landscape phones, every iPhone Duo layout and both mixed-input modes. Checked live previews, earlier entries after seeking, campaign payouts, automatic and interrupted breaks, split payments, both historical files and translated release notes. The preview appeared on the 45 layouts with a hidden log and stayed off the other 23.
- The current-format matrix ran during integration. Rechecked live play, breaks and payouts at 568×320 and split payments at 932×430 in both engines on the revised projection. Both old files passed all 68 layouts after removal of the matching heuristics. The new release catalog passed at 568×320 in both engines. Another 54 Chromium payment, reaction and prevention scenarios passed at 390×844, 568×320 and 1440×900. No physical devices were tested.
- All 2,490 tests passed with disposable PostgreSQL. The staged-media build, type and language checks and release catalog validation passed. After restarting port 4310, verified the health endpoint, HTML, script and stylesheet hashes, WebSocket game and browser versions and the Match log highlight.

### Initial ownership results · December 8, 2026

- All 174 decks played across 176 games. Checked 44,182 decisions, 176,728 projections and 231,290 detail rows, including 613 grouped breaks in omniscient playback. Each perspective exercised all 27 board events, 11 board detail kinds and 5 resource kinds. This measures category coverage. Individual combinations still need rules cases.
- All four [release 183 matches](tests/server/priorOutcomes.test.ts) reproduced the original choices and board facts over 440 cold restores. The restored links also matched uninterrupted play.
- Five walkthroughs passed all 68 responsive configurations each in Chromium and WebKit, including short landscape phones, every iPhone Duo layout, both mixed-input modes and the opponent preview on the 45 layouts with a hidden log. Checked live interaction and search, automatic, interrupted and manual breaks, signed-in replay with split payments, repeated Tithe and Nico effects, bank transfers, operation cleanup and What’s new in English and all 12 translations.
- Another 54 Chromium scenarios passed at 390×844, 568×320 and 1440×900 across payments, reactions and prevention. Browser checks used isolated builds during integration and emulated screens. No physical devices were tested.
- The integrated checkout passed all 2,477 tests with disposable PostgreSQL, the staged-media build, type and language checks, and a second 68-layout run for the combined release notes. After restart, the server on port 4310 served the matching script and stylesheet hashes, game version, browser version and Clearer match details release.

## Ice breaks and match log audit · December 8, 2026

- Compared the same game transcripts before and after at 390×844. Bukhgalter’s 4₡ break includes 2₡ of boosts and 2₡ for subroutines #1 and #2. The next entry shows the 2₡ gain. Marjanah’s 5₡ and Unity’s 2₡ breaks each use one entry. Also compared Anthill Excavation Contract, Pennyshaver and Hedge Fund with details open.
- Replayed 176 deterministic games using the deck library and Worlds lists. Checked 44,073 decisions from both seats, the public spectator view and the omniscient replay. Of 647 full breaks, 622 formed one entry. The other 25 followed earlier breaks or had an intervening effect and kept their action order. All costs reconciled with the projected payments. Checked clipped history, repeated sources, rewinds, missing frames and 8,998 additional views from rules tests. In 36 targeted Bukhgalter and Makler projections the gain appeared once, after the break.
- [Regression tests](tests/ui/logReceipts.test.ts) cover payouts in both ledger orders, private draws, bank loads, split payments, identical prices separated by a reaction, paused operations, the last fired ice instruction, replay seeks and older break entries. [Payment walkthroughs](tests/audit/paymentSequences.mjs) exercise both seats, disclosure and funding card inspection. Silent changes with no reliable matching action remain separate.
- All 68 [responsive configurations](#responsive-ui-checks) passed each of three walkthroughs in Chromium and WebKit. Checked both seats for full, interrupted and manual breaks, then signed-in replay, search, history and card inspection, then both seats for Anthill, Pennyshaver, Seamless Launch and Predictive Planogram. Covered short landscape, every iPhone Duo size and posture, folds, safe areas, mouse and touch. Earlier runs also covered live draws, opponent previews and What’s new across the same 68 layouts. Checked all 12 translations at 320×568 and 568×320. The log fit in every case. In Russian WebKit at 568×320, the Settings control behind the dialog extended 13 pixels past the viewport. No physical devices were tested.
- All 54 payment, reaction and prevention scenarios passed. The 21 additional run scenarios passed after allowing a Runner pass before rez in a disposable copy of that walkthrough. The checked-in run fixture still assumes the Corp acts first.
- The staged-media build, `npm run check`, all 12 language packs and all 2,465 tests passed with isolated PostgreSQL. Restarted the checkout server on port 4310 and verified health, script, stylesheet, manifest, matching browser and game versions and the Breaking ice release over WebSocket.

## Corp lockdowns · December 8, 2026

- Both seats passed all 68 [responsive configurations](#responsive-ui-checks) in Chromium and WebKit across the initial runs and retries. Used the built table with engine projections and real mouse, keyboard and touch input. Checked the operation reveal and hold, docking, both card inspectors, rotation, run controls, Hyoubu’s server choice, replay seeks, interrupted playback, reduced motion and expiry. Covered short landscape phones, all ten iPhone Duo sizes, folds, safe areas and mixed input. Retried timing checks after browser timeouts.
- Checked each warning and its diamonds for all five cards. Also stepped through the flip, hold, dock alignment, pointer cancellation and departure to Archives for every card in both seats at 568×320 and 1440×900 in both browsers. [Rules and projection tests](tests/ui/lockdown.test.ts) cover new servers, changes in ice protection, the chosen server disappearing, hidden agendas and expiry at the next Corp turn. On short screens the rule scrolls with the servers and the dock stays in view.
- What’s new passed all 68 layouts. Checked 1,320 localized board states and 264 inspector openings across 12 translations and 11 compact browser configurations. The screens were emulated. No physical devices were tested.
- The staged-media build, `npm run check` and all 2,472 tests passed in an isolated checkout. Verified the local server on port 4310, its health response, hashed bundles, manifest and WebSocket release.

## Hard Skirmish turn planning · December 8, 2026

- The [replay and Worlds study](bench/worlds2026/planning.md) covers 33 recorded losses, all 4,891 public pairings, a separate top-cut sample, and 12 extra pairings with unusual reveals and reorders. Each pilot uses only its own observations. The league checks remembered R&D positions and opposing hand cards against the board after the choice.
- All 2,544 game tests passed, including 20 new [planning regressions](tests/ai/planning.test.ts). The separate 416-test AI run, the archived 1,296-game benchmark, `npm run check`, the release catalog check and the build with staged media passed.
- What’s new passed on all 68 configurations above on the combined build. Each opened, read and closed the entry as an English guest and a signed-in player. The signed-in checks rotated through the 12 translations. They included touch, keyboard and focus return, mixed input, phone rotation, short landscape, all ten iPhone Duo sizes, folds and safe areas. No clipping or page errors appeared. These were emulated layouts.

## Psi games and varied Hard decisions · December 8, 2026

- The build with staged media, `npm run check`, all 37 focused checks and all 2,453 game tests passed with isolated PostgreSQL. The 1,296 archived evaluations reproduced `bench/scores.json` byte for byte.
- The [self-play study](bench/worlds2026/psi.md) covers 9,298 paired Worlds deals, 3,360 psi-focused deals and 2,100 fresh lockdown comparisons. Twelve salted league games repeated exactly. The run reviewer reproduced the five qualifying losses. Changing only the salt changed the length or winner of ten games.
- All 68 [responsive configurations](#responsive-ui-checks) passed in emulated Chromium and WebKit, including short landscape phones, every iPhone Duo size, posture and safe area, and mixed mouse and touch. Opened, scrolled and dismissed What’s new as a guest and signed in across English and all 12 translations. Imported a sealed Adrian Seis decision and a legacy version without the new budget, stepped both ways and closed each replay. Rotating the current replay kept its position. A malformed budget was rejected.
- During rotation, eight WebKit layouts initially reported a resize loop. The run marker now coalesces measurements after resize notifications. The full rerun passed without page errors. From both seats the marker and stops aligned on both ice, the approach and the server after forward and backward replay steps and rotation. No physical devices were tested.

### Follow-up across Skirmish difficulties

- The [psi loss study](bench/worlds2026/psi-losses.md) replayed 3,360 original deals and checked 19,348 more. In 1,890 Worlds games, all 207,781 sampled action decisions repeated exactly. A different private sample varied play at every Skirmish depth. Compared Easy, Medium and Adaptive against the previous pilots one seat at a time on 1,768 deals each.
- The staged-media build, `npm run check`, all 40 focused checks and all 2,468 game tests passed with isolated PostgreSQL. The 1,296 archived evaluations matched `bench/scores.json` byte for byte. Repeated 54 self-play games with identical digests and checked 33 policy and 72 Adaptive evaluations.
- What’s new passed all 68 [responsive configurations](#responsive-ui-checks) in emulated Chromium and WebKit, including short landscape phones, every iPhone Duo layout, folds, hinges, safe areas, and both mouse-first and touch-first input. Checked guests and signed-in players, English and all 12 translations, scrolling to the final bullet, wrapping, focus, Escape, touch dismissal and rotation in both directions. No physical devices were tested.
- Restarted the checkout on port 4310 and verified health, the served script, stylesheet and manifest against the build, matching versions and the More varied opponents release over WebSocket.

## Expandable match log and opponent previews · December 8, 2026

- In the same 390×844 position, Nico Campaign’s held credits now appear under the 3-credit gain, before the mandatory draw. Tapping the caption expanded just that entry and tapping the name opened the card. Compared two preview positions. The lower one covered the hand, so the game uses the top edge with a close button. Checked that repeated actions share a count, rotating to a visible log clears the preview and changing branches clears unread events.
- The live match, payment replay and What’s new walkthroughs each passed all 68 [responsive configurations](#responsive-ui-checks) in emulated Chromium and WebKit, including every Duo layout, short landscape phones, safe areas, folds and mixed input. Checked opponent previews on 45 layouts and their absence on 23 with a visible log. Checked dismissing and reopening through the unread dot, private draws, separate expansion of identical entries, the default and saved Detailed log setting, search, filters, keyboard controls, touch, card inspection, rotation and replay. No physical devices were tested.
- In both engines, checked the timed fade and remaining dot at 382×580 and 568×320, and the log heading and switch in all 12 translations at 320×568 and 568×320. All 51 payment, prevention and reaction scenarios passed in Chromium at 390×844, 568×320 and 1440×900, including seven simultaneous payouts and two distinct damage preventions.
- The [grouping tests](tests/ui/logReceipts.test.ts) cover two copies of Nico Campaign, trash, a mandatory draw, a split payment followed by a draw, a pool loss and an emptied bank from both seats and a spectator’s perspective. All 2,442 tests passed with isolated PostgreSQL and local card art. The staged-media builds and `npm run check` passed. Restarted port 4310 and verified health, the served manifest, script and stylesheet, matching game and browser versions and the release notes over WebSocket.

## One match log · December 8, 2026

- Removed both Last change panels. In matching Chromium screenshots the player row shrank by 36px at 390×844, and each player panel shrank by 52px at 1366×768. The log showed Sure Gamble’s cost, payout and move to the Heap, followed by an inspectable Mayfly draw.
- All 68 [responsive configurations](#responsive-ui-checks) passed live and replay walkthroughs in Chromium and WebKit, including short landscape phones, every iPhone Duo size, safe areas, folds and mixed input. Checked the compact log where visible, opening the full log, search, highlights, clearing filters, inspecting a draw, returning to play, rotation, keyboard shortcuts and replay seeking. The other player could neither see nor find the private card. Checked split run and Overclock payments, expiry and resolving piles. What’s new passed as a guest and signed in, covering English and all 12 translations across the runs. No physical devices were tested.
- Separate browser probes used projected positions in all 68 configurations. Opened Removed, expanded and collapsed player details where available, and checked the pile with an identity action. All 204 panel measurements fit. Checked both seats for offscreen payment placement and cancellation, tags, purges and advancement with or without the source in Archives. The [payment](tests/audit/paymentSequences.mjs), [prevention](tests/audit/preventionSequences.mjs) and [reaction](tests/audit/reactionSequences.mjs) walkthroughs passed 51 Chromium cases at 390×844, 568×320 and 1440×900.
- All 2,439 tests passed with isolated PostgreSQL. [Receipt tests](tests/ui/changeSummary.test.ts) cover private draws with identical captions, consecutive decisions without new log lines and the history limit. The staged-media build and `npm run check` passed. Verified port 4310 health, matching manifest and browser assets, and the release notes over WebSocket.

## Deep Dive and damage in Hard Skirmish · December 8, 2026

- The build with staged media, `npm run check`, all 23 focused Runner and tag-ice tests and all 2,439 game tests passed. The 1,296 archived board-only games reproduced `bench/scores.json` byte for byte.
- The [paired self-play study](bench/worlds2026/deep-dive.md) checks alternative central runs in 726 Whiteblade111 losses and follows the first playable sequence to the end. It separates deaths by source for Peter M and London, then tests both lists on 2,800 fresh deals each. Over the two full Worlds fields the Runner gained 101 wins and took 142 fewer flatlines on 12,448 paired deals. The individual lists still have uncertain win-rate changes.
- The revised Runner finished all 4,420 deals on earlier lists and variants with both decks modified. One earlier pilot stalled on a repeatable tag and end-the-run combination. Excluded that deal from the paired counts and checked that a decoder or a run on the asset’s own server still permits an approach.
- All 68 [responsive configurations](#responsive-ui-checks) passed in emulated Chromium and WebKit, including short landscape phones, every iPhone Duo size, safe areas, folds and mixed input. Checked What’s new as a guest and signed in, English and all 12 translations, scrolling, dismissal, focus and rotation. Imported a replay with the run-success flag and one without it, stepped forward and back, rotated on touch screens, closed and reopened the importer and rejected an invalid flag. No physical devices were tested.
- Restarted this checkout on port 4310. Verified health, byte-identical built manifest, script and stylesheet, matching game versions and the combined release notes over the game socket.

## Open decklists · December 7, 2026

- The build with staged media, `npm run check`, a final type check and all 2,438 game tests passed in the shared checkout. Coverage includes both seats’ consent, rematches with a different deck, replay and spectator boundaries, all Skirmish levels, changing visibility, hosted cards, both score areas, set-aside cards, resolving cards and removal from the game.
- Exercised the [responsive matrix](#responsive-ui-checks) in 68 emulated Chromium and WebKit configurations, including every iPhone Duo size, short landscape, split panes, safe areas and mixed input. No physical devices were tested. Checked room creation with both settings, public and invite-only seats, independent spectator choices, lobby badges and info, joining, Ready and Cancel ready, the sign-in gate and What’s new. English and all 12 translations were covered across the runs.
- In all 68 configurations a closed match kept the opposing list private and a Skirmish exposed starting counts before the mulligan with all locations unknown. Verified that Escape dismisses a location tooltip and leaves the inspector open. On a mid-run board, both seats could expand the player panels where needed, inspect the opposing list, read card details and grouped locations, return to the list, inspect ice and root at R&D and check their own remaining cards. Single-line rows measured 33px on portrait phones and 30px on short landscape and desktop.
- All feature assertions passed after rerunning cases affected by rebuilds and settling after rotation or focus. The shared runner also reported a ResizeObserver warning on WebKit rotation at 669×867, 669×902, 951×585, 951×620, 768×1024, 1024×768, 820×1180 and 1180×820. It reproduced on both seats of the same closed game with no inspector open.
- Restarted the local server on port 4310 and verified health, byte-identical manifest, script and stylesheet, matching browser and server versions and the new release notes over the game socket.

## Magdalene in Hard Skirmish · December 7, 2026

- [Matched self-play](bench/worlds2026/magdalene.md) covered every distinct Worlds cut and published Swiss pairing. Against the updated Corp, all five cut Magdalene lists improved over 7,000 deals, gaining 534 Runner wins in total. The two Swiss lists gained 74 wins over 1,272 deals. The separate controls include other Worlds identities, earlier decks and changes to both starting lists.
- Replayed the original 2,100 Magdalene deals after the final cleanup. Winners, turn counts, action counts and completed identity installs matched the evaluated policy on every deal. Four deals with all four pilot combinations also reproduced the reported outcomes. The archived board-only holdout matched `bench/scores.json` byte for byte.
- `npm run check`, the build with staged media and all 2,431 tests passed. Regression cases cover the actual discard and install, spare copies in hand, memory replacement, stacking discounts, damage risk, stored and installed breakers, and the cost choice for Khusyuk.
- Opened and closed What’s new as a guest and signed in, checked both bullets and scrolling through the last item, and cycled through all 12 translations. Verified Escape and focus return on desktop. The [responsive checks](#responsive-ui-checks) passed in 68 emulated Chromium and WebKit configurations, including short landscape phones, every iPhone Duo layout, split panes, safe areas, mixed input and rotation on ordinary touch layouts. No physical devices were tested.
- The local server on port 4310 passed its health check, served the exact built manifest, JavaScript and CSS, and sent the new release notes over the game connection.

## Worlds 2026 practice · December 7, 2026

All 32 [top-cut registrations](bench/worlds2026/README.md#registered-pairs) imported with their published identities and card counts. All 29 distinct cut decks and 111 separate Swiss lists passed Standard validation and text export followed by re-import. The 32 registrations include three copies of the same Corp deck and two of the same Runner deck.

[Matched self-play](bench/worlds2026/README.md#results-on-new-deals) used the same rules, lists and seeds for the previous and new pilots. On 6,300 fresh cut deals the Corp gained 151 wins and the Runner gained 157 with the opposing seat fixed. Changing both pilots moved the total by nine Corp wins in the other direction. The complete results include each deck on both sides of the matchup and the separate Swiss comparison.

- `npm run check`, the build using the staged media manifest and all 2,424 tests passed. After dropping the already published virus highlights, the build, checks and 35 focused release, import and AI tests passed again. The archived board-only holdout still reproduces `bench/scores.json` byte for byte.
- Two Playwright walkthroughs each passed 68 configurations using [the responsive matrix](#responsive-ui-checks). They covered Chromium and WebKit, short landscape phones, every iPhone Duo layout, split panes, safe areas, mixed pointers and rotation on ordinary touch layouts. No physical phones or folding devices were tested.
- In the workshop, searched for Worlds 2026, checked both result pages and loaded AugustusCaesar’s Runner. From Test, filtered each seat to Worlds 2026, verified 15 Runner and 14 Corp choices, selected the shared Peter M and London Runner and laura_42’s Corp, expanded compact details and checked both lists and counts. Switched sides, selected Hard, checked the open-list notice and reached the opening hand.
- Opened and dismissed What’s new as a guest and signed in, checked every bullet and the last item’s scroll position, and cycled through all 12 translations. Verified Escape and focus return on desktop. The local server served the updated manifest, JavaScript, CSS and release notes on port 4310.

## Virus purges in Hard Skirmish · December 7, 2026

In 3,762 games with virus decks, all 568 basic purges by the previous Corp came with at least three counters on Conduit. Only 29 also cleared Fermenter. Disabling the basic purge in the 333 games that used it cost 21 Corp wins and added 55 losses on R&D. In a separate 1,710-game comparison we forced the first available purge at two counters across all Fermenters. The Corp scored 150 fewer agendas, lost 37 more games on R&D and won 40 fewer games overall (813 to 773). These diagnostic runs used temporary decision logging and overrides.

The [revised policy](AI.md#when-to-purge) won 1,943 vs 1,941 in the first sample and 1,048 vs 1,049 in 1,920 development games with additional purge tools. The [larger comparison](AI.md#comparing-purge-timing) used other seeds, held the Runner at `325490a7` and matched every deal and deck substitution. Each row counts the same games under both Corp policies.

| Decks | Pairs | Previous Corp wins | New Corp wins | Gained | Lost |
| --- | ---: | ---: | ---: | ---: | ---: |
| 42 Corp × 34 Runner | 2,856 | 1,443 | 1,442 | 18 | 19 |
| Both decks changed | 5,712 | 3,177 | 3,174 | 38 | 41 |
| 5 Corp × 16 Runner with more virus interactions | 2,400 | 1,301 | 1,322 | 76 | 55 |

The wider field lost four wins and the focused field gained 21. Across this mix the change was +0.15 percentage points (approximate paired 95% interval −0.13 to +0.44). The games show a change in timing, with no clear overall win-rate gain. Basic purges rose from 660 to 1,750. The Runner collected 39,624 credits from Fermenter, down from 40,416. In 213 pairs the first different recorded virus decision was a new basic purge with matching public conditions, a charged Fermenter and fewer than three Conduit counters. In 149 of those games the Runner previously cashed out that turn. After the purge it did so in zero. Other counters could be present.

In `audit-virus/adv-jinteki/adv-anarch/2`, the Runner had zero credits on turn four. Without a purge, the Runner cashed out for eight and ran R&D twice. After the purge, it took two basic credits and skipped R&D. In `audit-virus/blackout/spar-anarch/5`, the Corp spent its turn denying two six-credit payouts and missed a chance to install Palisade and Embedded Reporting. The Corp won the original game by damage and lost the new one on R&D. The final result includes all later decisions in both games.

The build, static checks and 2,452 tests passed, including seven [purge decisions](tests/ai/purge.test.ts). The What’s new dialog passed all 68 emulated configurations above, including short landscape phones and all ten iPhone Duo sizes. Checked guest and signed-in views, English and all 12 translations across the run, scrolling, rotation, dismissal, keyboard focus return and mixed input. No physical devices were tested. After restart, port 4310 returned a healthy response, matching manifest, script and stylesheet, and the new release over WebSocket.

## Retiring the old database format · December 7, 2026

- Verified the [release 183 fallback](REPLAY.md#rollback) on isolated PostgreSQL. Started a Konjin encounter on 183, committed the Corp’s zero bid on the new build and confirmed that the original 183 release refused to advance the newer match. Running the same 183 code under a newer release number kept the bid private and accepted the Runner’s bid. The new build then read one debit and one psi result.
- Compared 28 games against 183 across Smart timing, manual windows and split funding. All 9,497 decisions and 9,525 replay frames agreed. A separate check cold-loaded every decision in four full matches against release 183 outcomes, including Heist.
- All 2,415 Node tests passed. Local builds using the production source filters passed 1,710 Bun rules tests and 129 packaged recovery tests. The 82-position PostgreSQL test still requires one insert per revision and zero rewrites. Static checks and the browser build passed.
- Restored a private backup of the local checkout and converted its 2,388 remaining older positions with the release 183 converter. Repeating conversion found zero changes. The new preflight accepted all 51 eligible games on the copy and after local conversion. Production had already completed conversion on 183.

## Production build inputs · December 7, 2026

- Recreated the filtered source trees locally after release 182 failed. The static checks, browser build and 1,716 isolated Bun tests passed. The server suite now checks which Skirmish bots may read an opposing list. The AI suite checks how the bot uses that information.
- All 21 adaptive and replay migration tests passed with the integration test helpers and a local PostgreSQL database. The Linux image build and rollout still require the production workflow.

## WebKit rotation with the match log open · December 7, 2026

WebKit reported intermediate board sizes during rotation. Running just the identity label adjustment or just the hand arrow update inside the resize callback reproduced the warning. The [shared layout observer](ui/table/observeLayout.ts) measures immediately on mount and combines later resize notifications into one update per frame. Scrolling still updates the hand arrows immediately.

- All 68 emulated configurations above passed the Precision Design replay walkthrough with page error checks enabled. Verified label fit, both players’ log entries, card inspection, rotation and seeking in both directions. The six previously affected WebKit layouts also passed five round trips per seat with an older replay, without warnings.
- A 35-card hand exercised paging in both directions, arrow visibility after rotation and the player details toggle where available. All 68 configurations passed, including a separate check of card lift and matching previews before and after touch input in both mixed profiles. WebKit can return the hand to the left edge on rotation at 1180×820. Verified the left arrow hid there and paging right restored it. No physical devices were tested.
- The build, static checks, language checks and 363 UI and frozen recovery tests passed. No replay format or fixture changes were needed.

## Precision Design and match log audit · December 7, 2026

Reviewed Corp, Runner, identity and shared effects for outcomes that only animated or changed the board. The log now covers Archives recovery, card-driven advancement, charge and other counter changes, deliberate deck placements, extra accesses and derezzes. Public draw sources, Boomerang’s target and Thunderbolt’s bonus are searchable. Ordinary cleanup, private reordering, shuffles with mixed origins and declined recoveries do not get individual card entries.

- All 2,444 Node tests and 1,716 Bun tests passed, along with the build, static checks and all 12 language packs. Local save preflight found 29 unchanged, 22 refreshed and none blocked.
- Compared 36 games against `e84ffe1c` using seeds 378801–378836, the last 24 with manual funding and timing windows. All 18,410 decisions agreed on inputs, menus, private game state and boards outside the transcript. Cold recovery and playback matched uninterrupted play including the new log across 18,446 frames.
- Compared the frozen outcomes with the prior engine at every step of the affected forks. In cases 7, 312, 317, 335, 336, 343 and 354, new lines aged earlier events out of the 18-line window. Checked that each changed event list was an exact suffix of its previous list and all other observations matched. Updated those answer digests and the review pin. The original serialized games and coverage are unchanged.
- All 68 emulated layouts above passed the What’s new walkthrough. In imported Runner and Corp replays, checked the pending choice, stepping forward and back, card privacy, wrapping, rotation, inspecting linked cards, desktop hover and keyboard controls, and mixed inputs. English and all 12 translations were exercised across the matrix. All interaction assertions passed. WebKit reported a ResizeObserver warning during rotation on 951×620, 540×720, 720×540, 768×1024, 1024×768 and 1180×820. Reproduced it with the original replay without the new entry at 951×620, 540×720 and 768×1024. No physical devices were tested.

## What’s new after build 181 · December 7, 2026

Compared the 44 commits from live build 181 (`0b3a7e5d`) through `6858cdd0` with the [upcoming release notes](server/releases.ts). A read-only ledger check confirmed the release ID was unused. The production build, static checks, 12 translation packs and all 11 initialization and release tests passed.

The What’s new dialog passed all 68 emulated configurations above. Each opened the notes in English as a guest and in a second language as a signed-in player, rotating through all 12 translations. Checked the title and every bullet, scrolling to the end, closing the dialog, touch rotation, desktop keyboard focus and mixed touch and mouse input. No physical devices were tested.

## Full recovery rerun and fresh seeds · December 7, 2026

The stronger [recovery checks](fuzz.ts) passed on the first attempt for all 6,000 seeds at `8d68d1a4`. Repeated the [original seven groups](#cold-recovery-under-nested-effects--december-7-2026) with the same settings, then added 1,000,000 to each seed for the fresh games. Both sets used Bun with `NODE_ENV=production CHECK_CONTINUATIONS=1`. Checked the seed lists, exit codes, wins and frame counts for all 400 batches of 15.

| Seeds | Games passed | Cold resumes | Replay frames | Reversed-menu reloads |
| --- | ---: | ---: | ---: | ---: |
| Original | 3,000 | 733,853 | 736,853 | 148 |
| Fresh | 3,000 | 729,293 | 732,293 | 148 |
| Total | 6,000 | 1,463,146 | 1,469,146 | 296 |

Each set exported 1,000 games per perspective. At each decision the fuzzer compared the entire recaptured private position and checked the next answer against uninterrupted play. It verified the exported boards and moves through game end.

The AI changed between runs. Separately, a temporary harness used the earlier engine and bots from `de5c65e8` to drive all 1,200 original AI games on the fixed engine. The current bots chose differently in 118 games. All 1,200 earlier paths passed the same recovery and playback checks, with matching recorded inputs, private state digests and winners. Combined with the 1,800 random games, they reproduced the earlier completed totals of 731,802 decisions and 734,802 frames. These extra runs reuse original seeds and are excluded from the table.

## Prometheus and Grafana · December 7, 2026

- All 2,438 game tests, the build, static checks, five dashboard publisher tests and the home provisioner's validation passed. [Telemetry checks](tests/server/gameTelemetry.test.ts) covered real Bun exports, a read-only board on a replica with older rules, cache reuse, incremental recovery, rollback and first results. The local save check found 28 unchanged, 22 refreshed and zero blocked. The restarted server on port 4310 matched the built files and WebSocket hello.
- Evaluated all 75 dashboard queries with a local Prometheus engine against 598 synthetic series and empty storage. Checked counter resets, a stale replica, single-release filtering and unique table cells. Live read-only queries returned resource samples for the game, proxy and database. The new Gameplay feed check detected the existing collector filter despite a healthy scrape.
- Local Grafana 13.3.2 served both dashboards with synthetic Prometheus data. All 68 emulated layouts above passed checks for the changed panels, horizontal bounds, a filtered release and toggling the fallback legend. Separately, changed the release and followed both dashboard links with the selected time range in desktop Chromium and short landscape WebKit, including rotation in WebKit. Grafana logged six ResizeObserver warnings during the layout run. No physical device checks or production changes.

## Cold recovery under nested effects · December 7, 2026

Ran [fuzz.ts](fuzz.ts) with `CHECK_CONTINUATIONS=1` and production settings. Each game uses sampled legal decks and compares a cold handoff at every decision against uninterrupted play. The playback check rotates Corp, Runner and omniscient perspectives between games and compares every exported board and move, including the terminal frame.

- The initial run used `de5c65e8`. Random play used seeds 10001–10900, manual funding 20001–20750, Hard and Medium with manual funding 30001–30525 and 40001–40300, Easy 50001–50300, full timing windows 60001–60150 and Hard with manual funding and full windows 70001–70075.
- Of 3,000 games, 2,998 completed on the first attempt. The two failed seeds and all five failures from the previous pass completed on the updated checkout. Another 300 fresh games passed against uninterrupted `de5c65e8` using `REFERENCE_GAME` (260 during the fixes and 40 on the final checkout). Across the 3,300 new seeds, counting successful runs once each, the checks covered 806,788 decisions, 810,088 replay frames and 162 additional reloads with reversed menus.
- [Printed ability tests](tests/server/printedRules.test.ts) stop before and after Clearinghouse or Reaper Function deals damage. They distinguish reactions to paying a trash cost from reactions to damage. Both forks of Biawak’s nested Greenmail and Zwicky decision keep the forfeiture, payout, draw choice and discounted rez in order. Seeds 10109 and 50217 now also run in CI.
- A separate [installation test](tests/server/position.test.ts) reproduced a lost reference in a legal Brân, A Teia and AMAZE Amusements game. The turn declaration preceded the run snapshot. Both now resolve to one installation, distinct from the discarded card. [Mandatory removals](tests/server/obligations.test.ts) and memory checks use their own matched windows. The fuzzer now compares the entire private position on recapture.
- The frozen corpus retains its original expected outcomes. Five frames now distinguish damage from trash and one settlement sample uses the shared installation representation. No other samples changed.
- Separately, 190 Heist games across 50 synthetic campaigns exercised all ten jobs, 19,337 decisions and 19,527 frames. Another 688 prepared scenarios exercised 6,693 mainline choices and 3,459 alternate answers, including nested encounters, bids, split payments and installs. Both runs passed. Prepared scenarios stop after the effect resolves.
- Static checks, the production build, 2,438 Node tests, 1,710 Bun tests and the packaged checks (129 Bun and three Node) passed. Local save preflight found 28 unchanged, 22 refreshed and zero blocked branches.

## Private replay choices and numeric bids · December 7, 2026

- The [frozen choice tests](tests/server/frozenPositions.test.ts) use the original Nightmare Archive and Business As Usual decisions with obsolete button text. Both the live recorder and historical converter preserved the actor’s choice. A revealed facedown card supplies its print without the physical handle. A hidden card keeps its server slot. Masked playback still hides the entire choice. Checked the three corrected descriptions against all 12 offline translations.
- The [bid tests](tests/server/continuations.test.ts) compare the private delta with its raw encoded value. Re-encoded the seven frozen bid rows with numbers and verified every materialized position against its original checksum. Six rows changed. The seven rows went from 3,381 to 3,333 bytes. A [v2 conversion](https://github.com/PenguinToast/trace-seven/blob/1dba96b2ae6daffa53cbcc8588ea16f456c49f4f/game/tests/server/backfillPlayback.test.ts) preserved a private zero bid through rerun and cold settlement. The 82-position PostgreSQL write test measured 64,754 bytes appended versus 243,388 under v2.
- [Console replacement](tests/server/obligations.test.ts) interrupted by memory loss and [two references to trashed ice](tests/server/position.test.ts) each failed cold recovery before these changes. The first test resumes the nested trash choice and checks credits, memory and both discarded cards. The second preserves the same installation for Devil Charm and the encounter after the ice leaves play.
- [Differential fuzzing](fuzz.ts) compared 500 games against `82c799d4` with 124,791 decisions and 125,291 exported and reopened frames. Seeds 1001–1200 sampled random moves, with manual funding from 1101. The AI played Easy (2001–2055), Medium (2101–2155) and Hard (2201–2265), with manual funding on Medium and Hard. Seeds 3001–3030 and 3101–3115 enabled timing windows, the latter with Hard and manual funding. Five of those 420 games exposed the two recovery defects above. Reran 1068, 1117, 2044, 2207 and 2262 successfully after the fixes and counted only complete runs. All 80 fresh games passed on the final candidate (4101–4150 random, 4201–4230 Hard with manual funding). Each game checked one perspective, rotating among Corp, Runner and omniscient.
- The shared checkout passed the build, static checks, 2,435 Node tests, 1,710 Bun tests, 126 packaged Bun tests and three packaged Node tests. A separate copy based on `82c799d4` excluded concurrent AI changes and passed the static checks and 183 focused tests. The local save preflight found 28 unchanged, 22 refreshed and zero blocked branches.
- The 68 emulated layouts above passed both English and Traditional Chinese replay walkthroughs (136 runs). Checked both Nightmare Archive choices and both virus variants, visible text, accessible slider descriptions, next and previous moves, the move list, jumping, rotation and keyboard controls where applicable. The English release note fit and closed on every layout. WebKit still logged the known identity label ResizeObserver warning when rotating into 540×720 from either tablet orientation. No physical devices were tested.

## Installing rules and resuming contests · December 7, 2026

- [Fresh processes](tests/recovery/installation.mjs) imported the position codec, position links, recording or engine first. All four round-tripped 197 subroutines and found all six damage threats and the discard trigger. Two processes installed different conditions and opening gains on the same compound Týr arrow. Both trash choices resumed with the initial gain intact, paid exactly once and reopened the successor delta.
- A [PostgreSQL conversion](https://github.com/PenguinToast/trace-seven/blob/1dba96b2ae6daffa53cbcc8588ea16f456c49f4f/game/tests/server/backfillPlayback.test.ts) imported storage first under Bun, converted a finished v2 game, checked its rewind history in another process and played through Týr’s payout. The [read-only production rehearsal](REPLAY.md#production-conversion-scope--december-7-2026) covered both import orders. Local preflight found 28 unchanged games, 22 with refreshed offers and none blocked.
- [Contest tests](tests/server/continuations.test.ts) checked nested psi bids, split funding, debit reactions, privacy and missing sources. The new frozen bytes omit the redundant payment terms. Expected outcomes and [coverage](tests/recovery/coverage.json) stayed byte-for-byte identical. Seven histories and 350 prepared matches cover 422 of 546 decisions, 106 of 195 printed progress types and 36 of 46 persistable mechanics. The other probes test individual questions or settlement.
- [Replay tests](tests/server/historicalPrints.test.ts) distinguished giving, taking and removing a tag from the same mode using only visible attribution. All 68 emulated layouts above passed the release notes and replay interaction checks. Imported a synthetic replay and checked visible captions, accessible slider text, stepping both ways, jumping from the move list, keyboard navigation and touch rotation where applicable. In WebKit, rotating into 540×720 triggered a ResizeObserver warning on both tablet orientations, also reproduced on an unchanged Shuffle caption. The other 66 runs passed the page error check. No physical devices were tested.
- Compared 50 randomized games, 30 Hard games with manual funding and 15 timing-window games against `f230c269`. The previous engine, uninterrupted play and cold recovery agreed on all 26,412 decisions. The [write test](tests/server/playback.test.ts) measured 64,846 bytes appended for 82 positions versus 243,459 bytes written by v2. It checked each row before the next move.
- Static checks, the build, 2,426 Node tests, 1,705 isolated Bun tests and 56 deployment-tool tests passed. With just the packaged server sources, 123 Bun recovery tests and three Node historical print tests passed. Building the Docker image remains a CI check.

## Recovering printed effects in v3 · December 7, 2026

- [Core isolation](tests/checkEffects.mjs) loads the match engine without any card pack and checks for print-specific branches. [Printed rule tests](tests/server/printedRules.test.ts) copy Týr’s arrow, replace the effect entry point and resume the mandatory trash through the payout. The [funding tests](tests/server/fundingRecovery.test.ts) distinguish a Runner activation from Corp-caused spending during a run.
- [Frozen coverage](tests/recovery/coverage.json) reached 422 of 546 decisions, 106 of 195 printed progress types and 36 of 46 persistable mechanics through whole matches. Seven histories cover 253 revisions. The 350 prepared matches cover 694 forks and 1,599 public inputs, with successor deltas reopened after each answer. The remaining 124 decisions and one historical mechanic have isolated coverage. For 89 printed abilities and nine mechanics only settlement is covered.
- The new cases include all six ice trash restrictions and Reanimation Protocol installing Piranhas with an additional rez cost. The latter caught a missing legal interruption. Of the seven recorded histories, only Týr’s trash choice changed identity. The result stayed the same.
- [Gameplay messages](tests/ui/gameplayMessages.test.ts) check the printed Lampades price on current and historical choices across the translated languages. The wording, controls and layout are unchanged.
- Compared 50 randomized games, 30 Hard games with manual funding and 15 timing-window games against `d05b387a`. Uninterrupted play, cold recovery and the previous engine agreed across 26,601 decisions. The comparison normalized only Lampades’ old duplicate caption field and compact price template, retaining the English label, amount and keys.
- The build, static checks, 2,422 Node tests and 56 deployment-tool tests passed. With concurrent AI edits excluded, the static checks and 209 focused tests passed. The packaged server files passed 123 Bun tests and two historical print tests under Node. The Docker image itself remains a CI check.
- The [PostgreSQL test](tests/server/playback.test.ts) inspected all 82 frames before the next move. The v3 writer appended 64,823 bytes of recording data versus 243,433 under v2. Local save preflight found 28 unchanged games, 22 with refreshed offers and none blocked. The standalone database has no deployment migration ledger, so the read-only preview called the converter directly. It checked 2,388 positions, found no invalid games and wrote nothing.
- See the [read-only production rehearsal](REPLAY.md#production-conversion-scope--december-7-2026) for historical conversion and preflight results.

## Validating v3 interruptions · December 7, 2026

- [Funding and prevention](tests/server/fundingRecovery.test.ts) kept the selected copy, including zero allocations and the next source on offer, after reversing the active cards. Verified that Self-modifying Code paid once and was trashed before searching. Checked Týr, copied and nested arrows, Humanoid Resources with A Teia, Mitosis, final modes, private bids and planned breaks. Seven synchronous card effects no longer register active progress.
- [Frozen positions](tests/server/frozenPositions.test.ts) include seven opening histories with 253 revisions and 325 prepared matches with 645 forks. The forks took 1,454 public inputs, writing and reopening successor deltas through the next action or victory. Negative trials rejected 2,879 duplicated and 2,693 removed activities. The candidate reads fixed synthetic bytes. It also checks 160 isolated questions and 98 settlement probes separately.
- [Coverage by rule](tests/recovery/coverage.json) through whole matches reached 382 of 541 decisions, 106 of 195 printed progress types and 36 of 46 persistent mechanics. The remaining 159 decisions and historical extraction mechanic have isolated coverage. For 89 printed abilities and nine mechanics we observed settlement only. This is a coverage limit. Those probes cannot establish whether a future card could interrupt them.
- Against `914cedab`, 50 randomized games, 30 Hard games with manual funding and 15 timing-window games matched for 26,601 decisions. Compared uninterrupted play, cold recovery and prior-engine outcomes. The PostgreSQL test wrote 64,714 payload bytes for 82 positions versus 243,366 previously, one insert per position and no rewrites.
- The [read-only production preview](REPLAY.md#production-conversion-scope--december-7-2026) converted 22,007 v2 positions in memory with zero blocked preflights or second-pass updates. The local preview covered 2,388 retained positions. Migration tests include rollbacks, reruns, missing and conflicting choices, pruned history and finished-game rewinds.
- All 2,415 Node tests passed on rerun. A guest-auth socket hit a broken pipe on the first run and passed in the 21-test auth suite and full rerun. The packaged recovery file set passed 122 Bun tests and two Node historical print checks. The restarted server on port 4310 matched the built HTML, JavaScript, CSS, manifest and WebSocket release. TypeScript, the rule and schema audits, all 12 languages, campaign audio and the build passed. No UI changes or production writes.

## Release candidate for v3 saves · December 7, 2026

- [Frozen recovery](tests/server/frozenPositions.test.ts) exercised 622 interrupted saves with 1,362 answers and four opening-and-delta histories with 208 answers. Another 111 probes checked settlement separately. These cover 541 decision identities, 202 printed progress types and all 46 persistable mechanics. An independent synthetic capture reproduced both files byte for byte. The first baseline comes from this candidate. The prior-engine comparison below covers differences from an earlier build.
- All 2,339 Node tests passed. Against `c98a3f16`, 50 randomized games, 30 Hard games with manual funding and 15 timing-window games matched for 26,750 decisions. The comparison checked moves, semantic choices, private digests and projected frames after cold recovery against uninterrupted play and the prior engine. Three runs also exercised reversed menu order.
- Tyr and Tributary finished after replacing the entry effect. Red Level Clearance kept the credits from its completed choice and used a changed rule for the next one. Changing Smart timing preserved a pending response and rejected its obsolete key. Corruption checks rejected an inconsistent Humanoid Resources parent, a swapped Konjin payer and a substituted move. The nested psi case checked both funding choices and a new contest inside a payment reaction.
- The [read-only production preview](REPLAY.md#production-conversion-scope--december-7-2026) converted 21,885 v2 positions in memory and checked all 299 playable games twice. The local preview covered 2,388 positions with 893 historical playback-only positions and zero invalid games. All 50 eligible local branches reopened. Regression tests also cover shared results, expired recordings, absent histories, abandoned Heists, retained forks and repeat conversion.
- A local Node microbenchmark compared the old and extended checksum over the same 440 materialized positions from four synthetic games. After two warm-ups, medians over ten alternating passes were 0.239 and 0.242 ms per position. Timing varied under load. The writer still computes one checksum per position. In the PostgreSQL test, 82 positions wrote 64,783 bytes of frame payload versus 243,451 previously, with no earlier frame updates.
- The packaged recovery file set passed 59 tests under Bun 1.4.4 and two historical print checks under Node. The local Docker daemons were offline, so the image build remains a CI check.

## Recovery from game state · December 7, 2026

- Compared the previous engine at `67d95682`, uninterrupted play and cold restores in 95 games. All 26,535 decisions agreed across seeds 1–50, 301–330 with Hard and manual funding, and 401–415 with manual timing. CI also checks four complete games against outcomes recorded at `15c36e10`, including 440 decisions across ordinary matches and Warehouse Heist.
- Checked 200 printed ability progress types, 48 mechanics, 541 decision schemas, 197 subroutines and 1,618 rule delegations. Exercised nested installs, simultaneous reactions, before and after draw interruptions, additional rez costs, copied ice, forced encounters, secret payments, stale responses and terminal results. Corrupt progress on a rewind ancestor blocked conversion.
- In the production Bun runtime with disposable PostgreSQL tables, the 82-position fixture wrote 65,053 payload bytes against 244,644 in v2. Each position had one insert and no rewrites. Checked viewer privacy, forks, handoffs between replicas and cancellation of a prepared play after rewind.
- The [read-only production inventory](REPLAY.md#production-conversion-scope--december-7-2026) on release 181 found 21,793 retained v2 frames. The deployed preflight reopened all 84 live games. The candidate still needs a production preview before conversion.
- Locally the candidate reopened 11 saves unchanged and refreshed 13. The read-only conversion preview checked 2,388 positions with zero invalid rows, zero writes and a projected reduction of 4,772,718 bytes. The 893 playback-only positions are from older local recordings. Only disposable schemas exercised conversion writes.
- All 2,287 Node tests and 67 production Bun integration tests passed. A first run saw a connection reset in guest registration. All 21 auth tests passed in isolation and the full rerun passed. The build covered 669 cards and 864 rulings, including five existing exceptions.

## Game transactions and ordered card effects · December 7, 2026

- Compared the engine at `6abcad8d`, uninterrupted play and recovery at every decision in 95 games. All 26,535 decisions agreed across seeds 1–50, 301–330 with Hard and manual funding, and 401–415 with manual timing.
- In a disposable PostgreSQL game the Corp’s Konjin bid wrote a 377-byte delta. It stored the amount once, left the pending encounter unchanged and charged both bids once after recovery. Across 82 positions the playback test wrote 67,817 bytes against 243,482 in the legacy format.
- Verified independent copies of a granted or variable subroutine, interrupted draws with a saved amount, source attribution and simultaneous triggers. Both the historical conversion and save preflight rejected a retired instruction on a rewind ancestor even when the current head was valid.
- All 24 local saves reopened, with 11 unchanged and 13 refreshed. The read-only backfill function planned 2,388 rows, including 893 playback-only positions, with zero invalid rows and a projected reduction of 4,715,838 bytes. The deployment registry was absent locally. Only disposable test schemas exercised writes.
- All 2,256 Node tests and 42 targeted production Bun tests passed. `npm run check` covered 941 registered choices and effects, 197 subroutines, 449 decision definitions and 1,515 delegations. The build passed. The restarted server on port 4310 matched the built assets and WebSocket version.

## Action and trigger recovery · December 7, 2026

- Compared 60 games with `d9d022df` using seeds 1–30, 301–320 with Hard and manual funding, and 401–410 with manual timing. The previous engine, uninterrupted engine and cold restores agreed at all 16,680 decisions. Each restore also re-encoded its action, response baseline and pending effects.
- In a disposable PostgreSQL game, the Corp’s Konjin bid wrote a 378-byte frame, down from 406 in the previous check. The private commitment supplied the historical amount and the resolution stayed unchanged. Both zero and one credit survived cold recovery. After a Runner bid of two and a jack out, the run counted once.
- Checked nested ice, divided payments, retained Runner passes, Winchester traces and Tatu-Bola’s original public handle after a move to HQ. All 2,245 Node tests and 38 targeted production Bun tests passed in the shared checkout. The nine conversion tests passed with additional checks for the active Sprint operation. The build and `npm run check` passed.
- All 24 local saves recovered. The read-only backfill function planned 2,388 rows with 893 playback-only positions, zero invalid rows and a 4,710,879-byte reduction. The local deployment migration registry was absent. The preview made no writes.

## Resuming pending effects · December 7, 2026

- `npm run check` checked 449 decision definitions and 1,549 rule delegations, then restored and re-encoded each decision in two seeded games. TypeScript, voice and all 12 language packs passed. The browser build covered 669 cards and 864 rulings with five documented exceptions.
- Compared 30 default games (seeds 1–30), 20 Hard games with manual funding (301–320) and 10 games with manual timing (401–410) to the engine at `173fe11d`. All 16,680 decisions agreed across uninterrupted play, cold recovery and the previous engine. The Hard games also exposed a Runner planner lookup for a facedown inner ice with open lists. The regression test compares the plan with and without that hidden layer.
- All 2,235 Node tests and 35 targeted production Bun tests passed. The PostgreSQL playback test recorded 82 positions with one opening and one delta per subsequent move. It wrote 68,908 bytes of frame and key data compared with 243,443 for the legacy writer. The five playback tests also passed after tightening the recursive check for controls and localized messages.
- In a disposable PostgreSQL match, the Corp’s 1-credit Konjin bid appended a 406-byte frame. A fresh store reopened the Runner’s bid without revealing the Corp’s amount or charging either player. Bidding 2 settled both payments once and moved the Runner to movement.
- All 24 local active saves recovered. The read-only backfill planned 2,388 rows, including 893 playback-only positions, with zero invalid rows and a projected reduction of 4,689,379 frame bytes. The local database lacks the deployment migration registry, so this preview used the backfill function directly. No local history was rewritten.

## Contesting the scoring remote · December 7, 2026

[Hard strategy](AI.md#scoring-pressure-in-hard-skirmish) · [Decision tests](tests/ai/contest.test.ts) · [Breach loop](OPTIONAL_CHOICES.md#repeated-encounters-during-a-breach)

The [previous comparison](#hard-ai-refinements--december-7-2026) ended 75 more games on R&D. Of 408 deals that switched to an R&D loss, 165 had been Corp wins. Of 333 that switched away, 155 became Corp wins. That leaves ten net lost wins and 65 changes between losing endings. R&D already had ice in 158 of the 165 reversals. In 137, the estimated route cost fit within the Runner’s bank plus three basic credits. Giving another layer broad priority in 6,612 development games avoided 128 R&D losses but added 149 HQ losses and 27 remote losses. The Corp scored 208 fewer agendas and lost 61 net games.

Nightshift fell from 252 to 236 wins in 456 deals. Only four of its 39 reversals first diverged by replacing a remote run. Eighteen displaced a draw and twelve displaced a credit. In 23 reversals the Runner later faced a likely agenda with at most three credits and no attractive basic run. Forcing the first plausible remote over a central in 74 selected games recovered 12 wins and lost 20. Hard now asks whether the chosen run really offers multiple accesses and whether either side can finish on a single agenda.

### What forcing a contest bought

In 6,612 fresh deals the new Corp chose the extra [contest](ai/corp/contest.ts) in 138 games. We recorded the first such decision in each game. The Runner stayed away 43 times and the Corp scored next turn in 40. It contested 95 times, stealing 50 agendas. The Corp scored 37 of the contested agendas next turn. After a steal, 33 of 49 Runners with a following turn had at most two credits left. The Corp scored a different agenda within two turns after 18 of the 50 steals, including 13 of those 33 low banks.

Replaying all 138 deals with just this option disabled kept the R&D change fixed. Allowing the play took the Corp from 93 to 100 wins, with 26 gains and 19 reversals. Six net wins came from contests where the Runner failed to steal and one from steals. These groups describe what happened after the decision. With both lines reaching the next Corp turn in 135 pairs, the Runner took 65 basic draws instead of 100, played or installed 57 cards instead of 89 and finished with 2.68 credits on average instead of 4.61. In the 104 cases with another agenda already in HQ the Corp gained nine net wins. The remaining 34 lost two. The solo play is still uncertain.

* On turn eight of `contest-sequel/adv-nbn/spar-anarch-steelskin_scarring/0`, waiting let the Runner install Verbal Plasticity, draw twice and end with nine credits. Installing Tomorrow’s Headline instead drew a steal and a tag clear. The Runner ended broke. The Corp installed Stoke the Embers behind the same ice on turn nine and scored it on turn ten. An R&D loss became a points win.
* In `night-future/bench-kakurenbo-spar-weyland/nightshift/4` the old Runner spent its last click on R&D on turn three. Drawing instead let it install Marjanah on turn four and win by stealing Send a Message from Server 2.

### Fresh matched games

[Reproduction](AI.md#replaying-the-contest-comparison) uses the Hard pilots from `82c799d4` as the baseline. All four pairings share the engine with the breach loop fix. Each column below changes only that seat against the previous opponent, with identical seeds and substitutions. The main comparison covers all 38 Corp and 29 Runner lists.

| Sample | Deals | Corp wins before → after | Gained / lost | Runner wins before → after | Gained / lost |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original lists | 2,204 | 1,176 → 1,185 | 26 / 17 | 1,028 → 1,043 | 64 / 49 |
| Both lists changed | 4,408 | 2,530 → 2,537 | 39 / 32 | 1,878 → 1,902 | 120 / 96 |
| Combined | 6,612 | 3,706 → 3,722 | 65 / 49 | 2,906 → 2,945 | 184 / 145 |

* The Corp conceded 28 fewer wins on R&D, 14 more in HQ and one fewer each on remotes and Archives. Of the previous R&D losses, 29 became wins. Eleven wins became R&D losses. The Corp scored 43 more agendas and ended 103 fewer turns flooded.
* The Runner won 80 fewer games on R&D, 58 more in HQ, 28 more in Archives and 32 more on remotes. Against the updated Corp it contested nearly the same share of exposed agendas (8,792 of 16,002 → 8,797 of 16,009), yet stole 35 more of them on that first turn (3,092 → 3,127).
* Against the updated opponent, changing the Corp alone again gained 16 wins (64 gained, 48 lost). Changing the Runner alone gained 39 (186 gained, 147 lost). The approximate paired 95% intervals against the previous opponents were −0.07 to +0.56 percentage points for the Corp and +0.05 to +1.13 for the Runner. They describe shuffle variation within this pool. The Corp gain is uncertain.
* The separate Nightshift comparison rose from 2,031 to 2,053 wins in 4,104 deals (139 gained, 117 lost, paired interval −0.23 to +1.30 percentage points). The base list and Friend of a Friend gained two apiece. Rotary gained 18. Across all three, the Runner won 26 more games on remotes. The base list gained 13 in 456 original matchups but lost 11 in 912 deals with both lists changed.
* Rechecking that last group on 2,280 fresh deals gave 1,124 → 1,132 wins (88 gained, 80 lost). Each pilot saw 4,739 agendas left out through a Runner turn. The Runner contested 2,367 → 2,373, stole 826 → 832 and let the Corp score uncontested 1,938 → 1,918 times. Pooling the two changed-deck samples for the base Nightshift list leaves three fewer wins in 3,192 deals (−1.01 to +0.82 percentage points). There is no clear improvement for that group. All final simulation arms completed without a stall.

The integrated build, static checks, all 2,435 tests and 12 language packs passed. The What’s new dialog passed on the 68 emulated layouts above, including short landscape, all ten iPhone Duo sizes, folds, safe areas and mixed input. Checked guest and signed-in text, English and all translations across the runs, scrolling, rotation, dismissal and keyboard focus. No physical devices were tested.

## Hard AI refinements · December 7, 2026

[Scoring and stealing under pressure](AI.md#scoring-pressure-in-hard-skirmish) · [Decision tests](tests/ai/raceWindows.test.ts)

In 6,612 development games the Corp often reached its last click with an already crowded HQ. Replacing just the final draw with a credit recovered only three of 57 selected Archives losses. An earlier attempt to install more aggressively scored 131 extra agendas but conceded 108 more wins on remotes and lost six net games against the first draw adjustment. The second pass required a funded score, a costly run and a steal that would leave the Runner short of victory.

Of 248 times the Runner left Méliès City Luxury Line behind, 243 came with no click left to pay for the steal. In selected losses by points with both players at five or more, trying the skipped central instead of drawing, taking a credit or clearing a tag won 47 of 341 HQ replays and 52 of 307 R&D replays. Those groups overlap and include only prior losses. The second pass prices each possible winning steal after the run and checks whether the run actually accesses that pile.

Each row compares one new Hard pilot against the same opponent as before. Both fresh batches used all 38 Corp and 29 Runner lists with identical shuffles and substitutions within each pair. The simulator recorded no errors.

| Sample | Deals | Corp wins before → after | Recovered / lost | Runner wins before → after | Recovered / lost |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original lists | 4,408 | 2,293 → 2,344 | 256 / 205 | 2,115 → 2,156 | 351 / 310 |
| Both lists changed | 8,816 | 4,835 → 4,937 | 472 / 370 | 3,981 → 4,004 | 632 / 609 |
| Combined | 13,224 | 7,128 → 7,281 | 728 / 575 | 6,096 → 6,160 | 983 / 919 |

* The Corp gained 37 and 116 wins across the two batches. It scored 357 more agendas, ended 2,334 fewer turns flooded and lost 122 fewer games to Archives and 63 fewer to exhaustion. It spent 13,610 more clicks taking a credit and lost 75 more games on R&D.
* The Runner gained 32 wins in each batch. Decisive steals moved toward R&D (+534) and HQ (+356), away from remotes (−599) and Archives (−178). Nightshift lost 16 net games. In a separate [alternate access sample](AI.md#testing-alternate-access) the Runner gained 35 wins in 2,280 games, from 954 to 989. Eru gained 39 in Advanced Anarch and lost ten in Docklands. The two Beatriz lists gained six combined.
* Approximate 95% intervals from paired winner changes were +0.62 to +1.69 percentage points for the Corp and −0.16 to +1.13 for the Runner. These describe shuffle variation in this self-play pool. The Runner gain remains uncertain. Against the updated opponent in the first 6,612 deals, changing only the Corp gained 56 wins and changing only the Runner gained 13.
* To reproduce, use the engine at `d05b387a` with these AI changes and set `BASELINE` to an unmodified copy of that revision’s `game/ai.ts`. Set `EXTRA_DAMAGE=1 EXTRA_SCORING=1 CORP_REVIEW=1`. Run `./with-bun bun league.ts evaluate two-pilots 2 baseline,baseline new,baseline baseline,new new,new`, then `two-pilots-mix 4` with `PERTURB=both`. Repeat as `repeat-pilots 2` and `repeat-pilots-mix 4` without `new,new`. Join by seed and compare the swaps. Use `EXTRA_ACCESS=1` and the four Runner lists in [the league instructions](AI.md#testing-alternate-access) for `central-shortcuts 15`.
* The isolated build, static checks and all 2,421 Node tests passed. With the engine at `8072fa20`, the build, static checks and 2,422 Node tests passed. What’s new passed 68 Chromium and WebKit layouts, including short landscape, all ten iPhone Duo sizes, folds, safe areas and mixed input. Checked guest and signed-in text across English and all 12 translations, scrolling, rotation, dismissal and keyboard focus. Physical devices were not tested.

## Central defense and Moon Pool · December 7, 2026

[Loss review and single-decision replays](OPTIONAL_CHOICES.md#central-defense-and-moon-pool). Both Hard pilots used the same engine at `c98a3f16`, with the new route hints in the candidate. Each pair shared a deal and deck substitutions. The first three samples repeat the previous draw audit. The fourth uses two new deals per pairing across 38 Corp and 29 Runner lists. Across all samples the simulator recorded no errors.

| Sample | Deals | Corp wins before → after | Gained / lost | Change in R&D losses |
| --- | ---: | ---: | ---: | ---: |
| Original lists | 3,306 | 1,739 → 1,745 | 48 / 42 | −19 |
| Both lists changed | 6,612 | 3,720 → 3,770 | 112 / 62 | −83 |
| Ten selected Corps, both lists changed | 3,480 | 2,041 → 2,044 | 54 / 51 | −24 |
| New deals, both lists changed | 2,204 | 1,229 → 1,243 | 37 / 23 | −7 |
| Combined | 15,602 | 8,729 → 8,802 | 251 / 178 | −133 |

The win rate rose from 55.95% to 56.42%. R&D losses fell from 2,108 to 1,975. Losses on HQ rose by 28, Archives by 14 and remotes by 19. Games ran 870 rounds longer in total and flooded Corp turns rose from 83,677 to 84,498. The Corp scored 95 more agendas. Kikai gained 11 wins while its Mitosis variant lost seven and scored 27 fewer agendas. The latter gave up seven more winning HQ accesses and six more in Archives.

* On the original 13,398 deals, the Corp recovered 20 of the 120 wins previously lost on R&D and retained 108 of the 121 wins previously gained there. Lists containing Eru or Beatriz accounted for 52 of 59 net wins. On the new deals, such lists accounted for eight of 14. Most of this evidence comes from Eru. Only 49 opposing lists across the paired deals included Beatriz, counting repeated deals.
* In the 187 Moon Pool filter games the Corp won 86 instead of 78, with 22 gains, 14 losses, 22 fewer scores and eight more flatlines. It recovered four of the ten losses with extra scores. Across all 1,810 deals with Moon Pool in the Corp list it gained eight net wins, including a tie at 102 wins each on the 211 new deals. This subset includes several policy changes and does not isolate the payment rule.
* For reproduction use `league.ts evaluate` with `EXTRA_SCORING=1 EXTRA_DAMAGE=1 CORP_REVIEW=1` and Hard against Hard in each revision. Run `optional-audit 3`, then `optional-mix 6`, `payoffs-new 12` and `central-route 2` with `PERTURB=both` on those last three. Restrict only `payoffs-new` to `CORP=nrdb92328,nrdb92415,blackout,adv-nbn,bench-kakurenbo-blackout,bench-mitosis-nrdb92328,undertow,adv-jinteki,bench-income-adv-hb,bench-income-adv-nbn`. Join by seed and verify equal swaps. These are paired self-play estimates against one Runner policy.
* Release notes passed all 70 Chromium and WebKit responsive checks including short landscape and iPhone Duo layouts. Physical devices were not tested.

## R&D decisions · December 7, 2026

[Filtering, ordering and optional draw audit](OPTIONAL_CHOICES.md#rd-filtering-ordering-and-draws) against `33b9b024`. Both pilots played Hard. Each pair used the same lists, swaps, seed and Runner.

| Sample | Deals | Corp wins before → after | Gained / lost | Flooded Corp turns before → after |
| --- | ---: | ---: | ---: | ---: |
| Original lists | 3,306 | 1,726 → 1,739 | 102 / 89 | 17,042 → 16,588 |
| Both lists changed | 6,612 | 3,678 → 3,720 | 182 / 140 | 34,759 → 33,938 |
| Fresh deals, ten selected Corps, both lists changed | 3,480 | 2,025 → 2,041 | 168 / 152 | 21,811 → 21,290 |
| Combined | 13,398 | 7,429 → 7,500 | 452 / 381 | 73,612 → 71,816 |

A flooded turn ends with at least two agendas taking up half or more of HQ. The combined win rate rose from 55.45% to 55.98%. Corp scores increased by 281, flatlines by two, and R&D exhaustion losses fell by seven. Winning steals rose by 39 on R&D and one on Archives, and fell by 24 on HQ and 80 on remotes. The first two samples guided tuning. The fresh seeds use selected archetypes and the same self-play opponent, so the combined result does not establish a tournament win rate.

Kikai gained 15 wins in 609 games and its Kakurenbo variant gained 17 in 261. The Mitosis Prime Time and Kakurenbo Blackout variants each lost two net games. The first revision cut 1,743 flooded turns but gave up 54 more games through R&D on the first two samples. Checking the next exposed card and the actual cost of installing and scoring from R&D reduced that to 37 more losses there, with 55 net wins, up from 35.

Repeat the [paid pressure comparison](#paid-traps-and-extra-tags--december-7-2026) with `BASELINE` pointing to an archived `33b9b024` pilot. Use the same three seed prefixes, repetition counts, deck filters and perturbations. With `CORP_REVIEW=1`, `review.research` records the Corp’s visible choices, HQ counts and bank for each relevant menu, when present. The numeric draw and filter tests use real card decisions, including the same Federal opening against different Runner lists.

The type, language, effect and progress checks and the staged-media build passed. The shared checkout passed 2,336 of 2,337 tests in one run. All 31 frozen-position checks passed after the concurrent recovery fixture update, including the one previously failing psi example. In the isolated AI snapshot, the tests that needed local media passed after restoring real asset paths. The release dialog passed 70 emulated Chromium and WebKit checks including short landscape phones, all ten iPhone Duo layouts, focus, rotation and safe areas. Physical devices were untested.

## Paid traps and extra tags · December 7, 2026

The [Corp payment audit](OPTIONAL_CHOICES.md#corp-payments-after-the-first-audit) includes the first-payment experiment, two example deals and counts for the revised choices. The old policy funded the bonus when it could afford it and accepted every Oppo Research payment. The new policy rechecks the marginal benefit at each decision. It also evaluates damage traps, pure tag traps and an optional shared payout.

| Hard self-play | Deals | Corp wins before → after | Gained / lost | Flatlines before → after |
| --- | ---: | ---: | ---: | ---: |
| Original lists | 3,306 | 1,722 → 1,726 | 9 / 5 | 292 → 293 |
| Both lists changed | 6,612 | 3,669 → 3,678 | 26 / 17 | 601 → 600 |
| Fresh deals, ten selected Corps, both lists changed | 3,480 | 2,017 → 2,025 | 26 / 18 | 466 → 470 |
| Combined | 13,398 | 7,408 → 7,429 | 61 / 40 | 1,359 → 1,363 |

The gain was small at 0.16 percentage points. The samples reuse archetypes, and the last group deliberately overrepresents decks with these decisions. Kikai gained one win across its 609 deals and its Mitosis variant gained six. The `nrdb92415` list lost two. The first version of the new policy undervalued extra tags when a base tag would stick. Checking remaining per-tag damage, accounting for spare funding clicks on a discounted agenda and including installed clears in damage planning together gained nine wins and lost five against that version.

To reproduce the win comparison, set `BASELINE` to an archived `67d95682` pilot’s `game/ai.ts` and enable `EXTRA_SCORING=1 EXTRA_DAMAGE=1 CORP_REVIEW=1 OPTIONAL_REVIEW=1`. Keep the Runner fixed. Run `./with-bun bun league.ts evaluate optional-audit 3 baseline,new new,new` for the first group, then set `PERTURB=both` and repeat with `optional-mix 6`. For `payoffs-new 12` also set `CORP=nrdb92328,nrdb92415,blackout,adv-nbn,bench-kakurenbo-blackout,bench-mitosis-nrdb92328,undertow,adv-jinteki,bench-income-adv-hb,bench-income-adv-nbn`. The original prompt counts come from running the archived pilot as `new,new` in its own snapshot because external baselines do not emit the optional review. The first-payment experiment used a temporary evaluator override.

All 2,291 tests, the type and language checks, the rule and progress schema checks and the build passed. The updated release dialog passed 70 emulated Chromium and WebKit checks covering localized text, opening, closing, rotation, focus, mixed inputs, short landscape phones, all ten iPhone Duo layouts, safe areas, folds, tablets and desktop. Physical devices were untested.

## Optional choices · December 7, 2026

The [prompt inventory](OPTIONAL_CHOICES.md) tracks generic yes answers across 38 Corp lists and 29 Runner lists. Both seats used Hard. Compare the `15c36e10` pilots with the revised pair on the same engine and deals. Set `BASELINE` to the archived `game/ai.ts` and enable `EXTRA_SCORING=1 EXTRA_DAMAGE=1 CORP_REVIEW=1 OPTIONAL_REVIEW=1`. Run `./with-bun bun league.ts evaluate optional-audit 3 baseline,baseline new,new`, then repeat with `PERTURB=both` and `optional-mix 6`. The archived pilot had a temporary marker on its generic affirmative branch to count that choice. The marker was observational.

| Lists | Matched deals | Runner wins before → after | Gained / lost | Flatlines before → after |
| --- | ---: | ---: | ---: | ---: |
| Original | 3,306 | 1,566 → 1,584 | 62 / 44 | 311 → 292 |
| Both changed | 6,612 | 2,895 → 2,943 | 107 / 59 | 627 → 601 |
| Combined | 9,918 | 4,461 → 4,527 | 169 / 103 | 938 → 893 |

With the old Runner held fixed on the 6,612 changed deals, the new Corp won 3,718 games compared with 3,717. Lightning Laboratory was the first difference in all seven flips. A separate 912-deal comparison tested making an exception for last-click Rotary with a possible winning steal and no known tag payoff outside a tag strategy. That gained seven Runner wins and lost ten, so the exception was left out. These comparisons measure self-play and include later changes in decisions and draws.

The type, language and build checks passed. All 2,285 tests passed in the working checkout. In the isolated AI snapshot, 2,270 of 2,272 passed on the full run. Both remaining media cases passed on rerun with local art files because the server rejects symlinks. The release dialog passed 70 emulated Chromium and WebKit checks across phones, short landscape, all ten iPhone Duo layouts, tablets, desktop, fold and safe-area layouts and mixed input. The checks exercised localized content, opening, closing, rotation and focus. Physical devices were untested.

## Trickster Taka upkeep · December 7, 2026

The [last-tag comparison](#when-to-spend-the-last-tag--december-7-2026) measured a weakness in the opposing pilot. The Runner assigned the generic optional-effect scores of 5 for yes and −0.5 for no. On the same 1,152 `pressure-late` deals it accepted **all 1,719 offers** in 621 games. In 174 games the Runner was clean at the prompt, took the tag and died to End of the Line on the next Corp turn. In 118 of those games End was the first action. The revised Runner won 73 of those 174 deals. Avoiding a flatline still leaves a game to win.

For example, in `pressure-late/nrdb92328/spar-anarch-trickster_taka/46`, the Runner ended turn four with two cards, six credits and no tags. Kikai had 14 credits. Keeping Taka gave Kikai a first-click flatline. Trashing it left Kikai playing Petty Cash, installing Anemone on HQ and drawing. The Runner stole Fujii Asset Retrieval from Archives to win on turn 11.

### Matched Hard games

Run `league.ts evaluate` with `BASELINE` pointing at the `374e278e` pilot, `EXTRA_SCORING=1 EXTRA_DAMAGE=1 CORP_REVIEW=1` and the six Runner lists from `pressure-late` below. Compare `baseline,baseline` with `new,new`. The first row repeats 48 deals per matchup against the same four Corps. The others use six per matchup against all 38 Corp lists with the Corp filter unset. These samples deliberately concentrate Taka decks. They do not estimate overall win rates against people.

| Sample | Deals | Runner wins before → after | Gained / lost | Flatlines before → after |
| --- | ---: | ---: | ---: | ---: |
| `pressure-late` | 1,152 | 355 → 449 | 156 / 62 | 524 → 401 |
| `taka-mix` with `PERTURB=both` | 1,368 | 505 → 556 | 114 / 63 | 156 → 130 |
| `taka-fresh` | 1,368 | 541 → 608 | 155 / 88 | 159 → 113 |

Changing only the Runner gave 448 wins on `pressure-late`. Against that Runner, the Corp from `5d554de2` won 703 and the Corp from `374e278e` won 704. The earlier eight-win gain shrank to one. Removing optional upkeep from the Corp’s follow-up forecast left 703 Corp wins. The Runner declined all 803 prompts with both pilots updated. The number of offers falls because a trashed companion stops asking.

### Is keeping the credits ever worth the tag?

On `taka-mix` and `taka-fresh` respectively, keeping Taka when no other resource was exposed and no material tag payoff remained gave 550 and 592 Runner wins. Requiring an installed breaker gave 551 and 595. Lowering the priority of basic clears when only the companion needed protection gave 549 and 596. Declining every offer gave 556 and 608. The first exception also led to 377 and 446 more basic tag clears across the games. These counts include later changes to the game. The six Runner lists leave deliberate tag strategies such as Sebastião’s first-tag install untested.

The final policy passed `npm run check`, the staged-media build, all 2,263 tests and 70 release-dialog checks. The first Portuguese title assertion ran before the language pack finished loading. The full repeat waited for the translated title and verified the title and bullets, opening, closing, scrolling, rotation and keyboard focus. Chromium and WebKit covered desktop, tablet, phones, short landscape and all ten iPhone Duo sizes. Chromium also covered display folds, safe areas and mixed input. Mobile checks used emulation. Physical devices were not tested.

## When to spend the last tag · December 7, 2026

### What happened in Kikai’s losses

The [previous comparison](#kikais-flatline-plan--december-7-2026) recorded 33 lost wins in 2,880 Kikai deals. In 30, the first difference was holding End of the Line. Three involved funding extra tags instead. In the 30 older winning lines, only two Runners still had a tag at the next Corp action, and just one took another End that turn.

Isolating the final-tag rule against `5d554de2` gave 191 Kikai deals with a surviving End hit. Firing produced 426 basic Runner draws against 48 when holding. It also removed the need for 142 basic clears and displaced 190 basic credit clicks. Basic runs fell only from 126 to 83. Across those deals, taking the hit gained 30 wins and gave up 40. Preserve the last tag by default.

In a separate replay analysis of 804 hit positions from the changed games across four tag decks and 760 from the expanded Runner pool, charged Trickster Taka was the strongest signal. With at least two hosted credits, 99 of 106 Runners were tagged at the next Corp action, 65 with fewer than four cards. With Taka listed but no ready copy, only 10 of 141 carried a tag. With Eru installed, 24 of 82 did. These groups can overlap and the sample is conditional on firing. A tag at turn end leaves no basic click to clear it, but the Runner might still spend the credits or let the companion go.

### Two recovered games

The updated pilot won 1,303 of the same 2,880 deals, up from 1,301 with no wins lost. Both gains came from Mitosis Kikai. The unmodified Kikai list stayed at 650 of 1,440. These examples explain the decisions and do not establish a general win-rate gain.

- In `damage-confirm-mix/bench-mitosis-nrdb92328/adv-criminal/1`, the Corp drew three times on turn 12 and lost through Archives. The new line cuts the grip from five to one, installs and advances Blood in the Water, then scores and spends Phật’s counter for the flatline.
- In `damage-confirm-mix/bench-mitosis-nrdb92328/nrdb98898/29`, the Corp replaced two resource trashes with End and a credit before Oppo Research. The Runner cleared both tags and passed with two cards. Arruaceiras Crew gave another tag on the following turn and the second End won on turn five.

### Fresh comparisons

Run `league.ts evaluate` with `BASELINE` pointing at `5d554de2`’s `game/ai.ts`, policies `baseline,baseline new,baseline`, `CORP=nrdb92328,bench-mitosis-nrdb92328,adv-weyland,blackout`, and `EXTRA_SCORING=1 EXTRA_DAMAGE=1 CORP_REVIEW=1`. The first two rows use 12 repetitions per matchup with all 29 Runners. The third uses 48 with `RUNNER=sidechannel,adv-anarch-trickster_taka,adv-criminal-trickster_taka,snowmelt-trickster_taka,spar-anarch-trickster_taka,sidechannel-friend_of_a_friend`. The same frozen Hard Runner pilots both sides of each comparison.

| Prefix | Deals | Corp wins before → after | Gained / lost | Flatlines before → after |
| --- | ---: | ---: | ---: | ---: |
| `pressure-open` | 1,392 | 838 → 838 | 1 / 1 | 515 → 515 |
| `pressure-both` with `PERTURB=both` | 1,392 | 857 → 858 | 1 / 0 | 461 → 462 |
| `pressure-late` with Taka lists | 1,152 | 789 → 797 | 9 / 1 | 514 → 524 |
| Total | 3,936 | 2,484 → 2,493 | 11 / 2 | 1,490 → 1,501 |

The Kikai pair gained six wins and lost one in 1,968 deals. Across all four Corps the original 15 Runner lists and their perturbations had zero winner changes in the first two rows. Eight of nine net gains came from the deliberately enriched late-tag sample. Even a correct tag forecast can fail. In `pressure-open/blackout/sidechannel-friend_of_a_friend/1`, the Runner took four basic draws and survived with five tags and four cards. In `pressure-late/nrdb92328/spar-anarch-trickster_taka/37`, Kikai faced two tags and a two-card grip but lacked a second End in HQ.

The build passed `npm run check`, the staged-media build, 2,262 tests and 70 release-dialog checks. Chromium and WebKit covered desktop, tablet, phone and short landscape. Chromium also covered all iPhone Duo layouts, safe areas and mixed touch and mouse inputs. Checks covered translated title and bullets, fit and scrolling, rotation, opening and closing, and keyboard focus return. Mobile devices were emulated. Physical devices were not tested.

## Kikai’s flatline plan · December 7, 2026

### Scoring enables damage

On 1,440 paired deals with the `bd579466` Hard pilots, stock Kikai and the Mitosis variant won 626 games, including 498 flatlines. Restricting ordinary agenda installs through `agendaRoom` to same-turn scores left 418 wins and 412 flatlines. This still allowed replacement installs and other routes. Across 120 separate stock deals (`score-kill/<runner>/<0..7>`), suppressing just the False Lead forfeit and choosing again lost 13 wins and gained two. Flatlines fell from 38 to 28. In `score-kill/adv-anarch/1`, scoring False Lead before playing Oppo Research let the Corp take the Runner’s last two clicks and follow up with End of the Line.

The old pilot won all 236 games that offered End of the Line against fewer than four cards. The Runner survived 187 of 422 resolved hits. Saving the final tag can preserve both an operation and a reason for the Runner to spend clicks clearing tags. Two alternatives failed on the same 1,440 deals. Drawing for a missing payoff before Oppo Research cost 13 net wins, as did broadly prioritizing False Lead when holding either combo piece. Prioritizing an early Phật install in a separate 90-deal sample raised installs from 91 to 114 but cost four wins. The Runner trashed 78 of the original 91 before the following Corp turn.

### Fresh paired deals

[Run the league](AI.md#reproduce) with `BASELINE` pointing to `bd579466/game/ai.ts` in a separate source copy, `EXTRA_SCORING=1 CORP_REVIEW=1`, and policies `baseline,baseline new,baseline`. Use `finish-damage` with 18 repetitions against all 15 constructed Runners for the seven Corps below. Repeat with `PERTURB=both` and prefix `finish-damage-mix`. Add `damage-confirm` and `damage-confirm-mix` with 30 repetitions for the first four Corps. In each mixed deal, three playsets change on each side. The Hard Runner stays fixed.

| Corp | Deals | Wins before → after | Gained / lost | Flatlines before → after |
| --- | ---: | ---: | ---: | ---: |
| Kikai (`nrdb92328`) | 1,440 | 640 → 650 | 21 / 11 | 485 → 496 |
| Mitosis Kikai (`bench-mitosis-nrdb92328`) | 1,440 | 649 → 651 | 24 / 22 | 513 → 512 |
| Blackout (`blackout`) | 1,440 | 1,105 → 1,137 | 62 / 30 | 565 → 583 |
| Weyland (`adv-weyland`) | 1,440 | 873 → 890 | 48 / 31 | 275 → 279 |
| `adv-jinteki` | 540 | 257 → 257 | 0 / 0 | 77 → 77 |
| `doubleblind` | 540 | 247 → 247 | 0 / 0 | 71 → 71 |
| `undertow` | 540 | 318 → 318 | 0 / 0 | 95 → 95 |
| Total | 7,380 | 4,089 → 4,150 | 155 / 94 | 2,081 → 2,113 |

Original lists gained 48 wins and changed lists gained 13. The two Kikai lists gained 10 and two respectively. Their combined change was +0.42 percentage points (approximate paired 95% interval −0.18 to +1.02, treating deals as independent). Across all decks it was +0.83 points (+0.41 to +1.25). These are results against one policy. The three decks without a regular tag payoff saw no winner changes. [Targeted tests](tests/ai/damagePlan.test.ts) cover the rare score tie and payment boundary. A six-credit Moon Pool line can afford both See How They Run and Phật against a one-card grip. At five it cannot count the extra damage.

In `finish-damage-mix/nrdb92328/spar-anarch/5`, holding End on turn four let Kikai play Petty Cash, guard HQ and trash Eru Ayase-Pessoa. A later Archives run gave the Runner a tag and Kikai finished on turn ten. In `finish-damage/bench-mitosis-nrdb92328/sidechannel/10`, the old pilot hit on turn five, the Runner drew three cards and took another tag to keep Trickster Taka, and a second End won on turn six. The new pilot trashed Taka and lost through Archives. Predicting whether the Runner will voluntarily take another tag remains an open problem.

The 7,380 pairs used the engine from `bd579466`. After the history changes in `1029c7d4`, repeating the first four deals per matchup in both `finish-damage` runs reproduced all 840 pairs exactly on winner, steps, turns, swaps and Corp review fields. The combined build passed `npm run check`, the staged-media build, 2,259 tests and 70 release-dialog checks. Chromium and WebKit covered desktop, tablet, phone and short landscape. Chromium also covered every iPhone Duo layout, safe areas and mixed touch and mouse inputs. The checks opened and closed What’s new, verified translated text, scrolling and fit, rotated phones and checked keyboard focus return on desktop. Mobile screens were emulated. No physical device checks.

## Kikai and Mitosis Weyland · December 7, 2026

### Is Mitosis causing the losses?

The two [benchmark variants](bench/scoringLists.ts) replace three copies of Petty Cash in Kikai and three copies of Sprint in High Rise. Neither result describes the unmodified list. With the `6abcad8d` pilots the [route review](AI.md) ran 150 deals against each of 15 Runners per list, using `twin-audit`. After the first play it replayed that deal with further plays of the operation blocked starting at that same decision. Both pilots retained the same cards, legal discard options and opponent lists. The experiment measures using Mitosis when selected. It cannot measure the value of replacing a different card at deck construction.

| Corp | Played / deals | Target scored by next turn | Wins with / without | Gained / lost |
| --- | ---: | ---: | ---: | ---: |
| Kikai | 16 / 2,250 | 16 | 7 / 4 | 5 / 2 |
| Weyland | 84 / 2,250 | 68 | 53 / 54 | 14 / 15 |

All 84 Weyland targets were Send a Message. The Corp was ahead by 1.88 points on average through the following turn, but held 7.13 fewer credits. Accepting an estimated grip answer risk up to 20% instead of checking for any affordable listed breaker increased use to 29 and 123 games respectively. That gained two wins on Kikai and cost four on Weyland. We kept the existing breaker check.

### Different plans, same scoring budget

The final comparison used new deals against the same Hard Runner from `6abcad8d`. Each Corp played 50 deals per Runner on the original benchmark lists (`final-pair`) and 50 with three legal playset changes per side (`final-varied`). Both pilots received the actual opposing list. The [league](league.ts) used `EXTRA_SCORING=1 CORP=bench-mitosis-nrdb92328,bench-mitosis-spar-weyland CORP_REVIEW=1 REMOTE_REVIEW=1` with `baseline,baseline new,baseline` and `PERTURB=both` for the second set.

| Corp | Original wins | Both lists altered | Combined wins | Gained / lost |
| --- | ---: | ---: | ---: | ---: |
| Kikai | 313 → 313 | 329 → 331 | 642 → 644 | 27 / 25 |
| Weyland | 441 → 456 | 472 → 485 | 913 → 941 | 71 / 43 |

We replayed all 166 winner changes and matched winners and game lengths. First differences identify decision points. Later draws and responses can change the result.

- **Weyland** won 850 of its original 913 wins on points. In all 114 flips the earlier pilot first installed an agenda, including 72 copies of Send a Message. In `final-varied/bench-mitosis-spar-weyland/nrdb99237/41`, three credits behind Whitespace left only one after the projected rez. The Runner stole the agenda. Waiting a turn left seven behind the same ice and the Corp scored. Across 1,500 games, first handoffs scored on the next Corp turn rose from 2,885/4,241 to 3,121/4,177. Immediate steals fell from 777 to 725. Turns waiting with agendas increased from 7,300 to 8,464.
- **Kikai** won 521 of its original 642 wins by flatline. The first difference in 40 flips was the card returned to R&D, split 20 wins each. In `final-pair/bench-mitosis-nrdb92328/sidechannel/19`, discarding Diviner kept Moon Pool and let the Corp score Longevity Serum next turn. This is a real missed line. Two net wins are too few to establish a general gain. In a separate 600-deal trial, drawing for a recycling asset whenever the bank and hand had room cost six net wins. We kept normal draw priorities.

A broader discard rule that also threw away delayed installs missing a piece lost seven net wins on 2,400 exploratory deals. The final pilot limits that preference to returns to R&D and protects usable accelerators on mandatory discards. It also checks the optional second Mitosis install against the chance of exposing a winning steal from HQ after the covering ice leaves.

### Transfer beyond the two lists

For 38 Corp lists × 15 Runners × six deals in each condition, wins rose from 1,700 to 1,712 on `full-clean` and 1,858 to 1,864 on `full-swaps`. Of 6,840 games, 241 changed to wins and 223 changed to losses. The gain was small and uneven across lists, with 18 up, 17 down and three tied. Kikai and Weyland variants went 74 → 74 and 126 → 124 on their smaller 180-deal slices. First handoffs scored next turn rose from 9,754/15,973 to 10,415/15,654, but HQ losses rose from 939 to 946 and exhaustion losses from 91 to 100. More successful scoring attempts do not guarantee more match wins.

Checked the What’s new dialog in Chromium and WebKit at all 29 responsive sizes, including short landscape phones and all ten iPhone Duo layouts. Chromium also covered eight display and safe-area overrides and both mixed-input modes. Checked translated text, scrolling, rotation, dismissal, reopening and keyboard focus in emulation.

## Keeping scoring routes · December 7, 2026

### The nine Corp regressions

These nine lists were selected for losing wins in the [previous comparison](#fresh-comparison). The original columns use the same 180 deals per list and the Hard Runner from `e0156a0c`. The repeat uses 360 new deals per list against the Hard Runner from `d9d022df`. Each sample splits evenly between unchanged lists and three legal playset substitutions per side. The repeat compares the pre-remote Corp, the pilot with remote and hand changes, and the revised recycling policy.

| Corp | Original before | Remote only | With recovery | Repeat before | With recovery | Revised |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Income NBN | 102 | 95 | 96 | 197 | 206 | 206 |
| Income Undertow | 67 | 66 | 63 | 136 | 145 | 147 |
| Kakurenbo Jinteki | 83 | 84 | 82 | 154 | 157 | 158 |
| Mitosis Kikai | 86 | 86 | 79 | 161 | 154 | 155 |
| Mitosis Jinteki | 100 | 99 | 99 | 209 | 214 | 214 |
| Mitosis Weyland | 121 | 120 | 120 | 212 | 210 | 210 |
| Built to Last | 91 | 89 | 89 | 163 | 165 | 165 |
| Doubleblind | 87 | 86 | 85 | 148 | 163 | 163 |
| Sparring HB | 94 | 94 | 93 | 179 | 181 | 181 |
| Total | 831 | 819 | 806 | 1,559 | 1,595 | 1,599 |

Remote changes gained 19 wins and lost 31 on the original nine. In 25 losses the first difference was a remote install. Through the following Corp turn, only the previous pilot scored in five games, only the remote pilot in one, both in five and neither in 20. Some windows slipped away. Allowing the first income remote to count unfunded ice cost seven wins in a separate paired trial, so the funded defense rule stays.

Adding hand recovery gained 33 and lost 46. In games that first diverged on an early Spin Doctor rez the split was 14 gained and 25 lost, versus 19 and 21 for discards. The same early rez gained 40 net wins on the other 29 lists. A first difference can change every subsequent draw and decision. Seven of the nine improved on the repeat before this revision. Kikai and Weyland still trail the earlier pilot.

### Which cards to keep

In `regress-changed/bench-mitosis-nrdb92328/sidechannel/5`, Spin Doctor used to shuffle away two copies of Send a Message. Waiting let Moon Pool convert them into counters to score False Lead on turn nine. In `route-original/bench-kakurenbo-nrdb92328/nrdb99237/4`, Moon Pool protected Archives without trashing Longevity Serum. The Corp scored it on the next turn. [Engine tests](tests/ai/handRecovery.test.ts) also exercise a forced Archives rescue, protected Regenesis, an immediate Kakurenbo target, simultaneous choices and the accelerator needed after Sprint.

The revised pilot recovered one win on the original 1,620 deals. On the 3,240 repeat deals (`regress-control` and `regress-changed`, 12 per pairing) it gained five wins and lost one. The broader trial used 38 × 15 lists and six new deals per pairing in each condition, with the same `d9d022df` Runner in both arms.

| New deals | Previous Corp wins | Revised | Gained / lost |
| --- | ---: | ---: | ---: |
| `route-original` | 1,685 | 1,688 | 4 / 1 |
| `route-remix` | 1,855 | 1,855 | 1 / 1 |
| Total | 3,540 | 3,543 | 5 / 2 |

The 32 games with changed results or audit metrics first diverged on 10 discards, seven Moon Pool choices, six Spin Doctor activations, five Longevity Serum choices and four Sprint shuffles. The two lost wins involved feeding Regenesis against Docklands and delaying Spin Doctor against Sparring Shaper. Neither loss demonstrates that a different choice would be better on average.

There were nine more scores, but only seven winners changed in 6,840 games. This is too little evidence for a general win-rate claim. The broader experimental policy lost 16 net wins in a separate 6,840-deal trial. It also promoted early Spin Doctor installs in decks with higher hand limits and kept nonwinning scores through direct HQ shuffles. Both changes were dropped.

Checked the translated What’s new dialog in Chromium and WebKit across the responsive matrix, including short landscape phones, simulated safe areas, every iPhone Duo layout and mixed touch and mouse input. Checked opening, scrolling, rotation, dismissal, keyboard focus and reopening. Device coverage used emulation.

## Remote defense and HQ recovery · December 7, 2026

### Why the first layer failed

We audited 6,840 Hard games at `e0156a0c` with seeds `watch` and `varied`. Each group paired 38 Corp and 15 Runner lists six times. The latter replaced three legal playsets on each side. Count each installed agenda once at its first handoff to the Runner, then follow that copy through the next Runner turn. These are theft rates per exposed agenda, including turns when the Runner never attacked the server.

| Corp forecast at handoff | Stolen that turn | Rate |
| --- | ---: | ---: |
| Lone stop, cards in grip and a matching affordable breaker still unaccounted for | 525 / 2,135 | 24.6% |
| Other lone stops | 232 / 2,142 | 10.8% |
| Multiple layers with a stop | 399 / 3,824 | 10.4% |
| No stop and estimated tax within three credits of the Runner's bank | 1,058 / 1,873 | 56.5% |

Of 4,491 ordinary remote placements with agendas in HQ and a choice of ice, just 14 passed up a visible stop for a route without one at the current budget. In another 85 cases the chosen first stop had a potential affordable breaker while an alternative had none. This screen assumes the same server and available credits. It misses bad allocations to other servers, future income and answers the old forecast could not see. It does not prove the alternative would win.

[Forced runs](tests/ai/remoteAnswers.test.ts) found six forecast errors in nine selected situations. An upgrade or another toll could hide visible ice removal, Self-modifying Code could find Botulus, and Malandragem could bypass the sole stop. The Corp also missed a real stop when a fresh Flyswatter would purge Audrey's counters. [Placement and rez checks](tests/ai/corpRezReview.test.ts) reproduced choosing Flyswatter over Palisade into Crew, missing Ward's rez surcharge, and spending the last three credits on a breakable Palisade instead of Afshar.

Using the Runner's list to rank first layers was safer than broadly delaying ordinary scores. In a development comparison, declining single-layer attempts at 35% estimated grip risk with fewer than three agendas in HQ and enough R&D left cost 11 wins on original lists and eight on altered lists. The threshold was dropped.

### Fresh comparison

The [paired run](AI.md#reviewing-remote-defense) used new seeds and the same Hard Runner from `e0156a0c` throughout. The middle pilot uses all the remote and rez changes with the old hand policy. Both sides received their actual opponent list after any substitutions.

| Sample | Deals | Previous wins | Remote changes | With hand recovery | Gained / lost overall |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original lists | 3,420 | 1,677 | 1,678 | 1,708 | 173 / 142 |
| Both lists altered | 3,420 | 1,811 | 1,831 | 1,848 | 150 / 113 |
| Combined | 6,840 | 3,488 | 3,509 | 3,556 | 323 / 255 |

The remote changes gained 21 wins (115 gained, 94 lost), including 20 on altered lists. Adding hand recovery gained another 47 (228 gained, 181 lost). This order includes interactions between the two changes. The combined gain was 0.99 percentage points. Across the two samples, 24 Corp lists gained wins, five tied and nine lost wins. First-turn steals behind ice fell from 3,008/15,588 (19.3%) to 2,944/15,676 (18.8%). The clearer shift was fewer attempts with no stop and a cheap route, down from 2,091 to 1,860. Even with the new evaluator, apparent stops still lost about 14% of agendas in both arms. Draws, installs, surprise run events and decisions to attack elsewhere matter. The samples describe these bot matchups and cannot establish gains against human players.

### Spin Doctor and Moon Pool

A separate 2,070-deal hand-only comparison (`hand-check`, six deals per pairing for stock Spin Doctor lists, 18 for lists with Moon Pool including the three custom Kikai variants) improved from 1,011 to 1,040 wins. The old Corp usually kept surplus agendas through mandatory discard. The new pilot planned 1,092 surplus discards across 684 deals with Spin Doctor active. Moon Pool was already used 1,072 times. The new pilot used it 1,074 times, including seven times to prevent a potential winning HQ steal. That is too few to estimate a win-rate effect. [Engine fixtures](tests/ai/handRecovery.test.ts) cover the subsequent Archives run, multiaccess and existing agendas waiting to be recycled.

In the fresh comparison, turns ending with at least two agendas filling half or more of HQ fell from 35,205/97,520 to 33,095/97,845. Mitosis Kikai fell from 49 to 36 wins on 90 original deals but rose from 37 to 43 on the altered deals. A separate `pool-rematch` across stock Kikai and three variants (18 deals per pairing) gave 423 → 457 wins in 1,080 games, including 106 → 116 for Mitosis. Keeping a second agenda whenever Moon Pool was in hand or installed gave 454 wins, so we kept the simpler discard rule.

**Validation.** The isolated candidate passed all 2,233 game and server tests, TypeScript, rule checks, 473 campaign clips, all 12 languages and the production build. Three art checks initially failed because of the isolated copy's media paths. All passed after linking the files into the expected directories and rerunning the full suite. All 70 Chromium and WebKit release-note checks passed, including short landscape phones, every Duo layout, rotation, scrolling, keyboard focus and mixed input. Physical devices were not tested.

## Archives recovery and central defense · December 7, 2026

### What Kakurenbo adds

[Paired replays](AI.md#archives-recovery-and-central-defense) used the Hard pilots at `ad3d2aaf`. The control disables Kakurenbo at its first use while keeping the same card, shuffle and opponent. Count the first use per deal and follow the physical agenda. An agenda in HQ before playing the operation counts as an HQ play even though it goes through Archives.

| Matchups | Deals | Starting zone | Plays | Same agenda scored without → with | Corp wins without → with | Gained / lost |
| --- | ---: | --- | ---: | ---: | ---: | ---: |
| Ten Kakurenbo variants × 15 constructed Runners | 12,000 | HQ | 532 | 397 → 433 | 427 → 439 | 41 / 29 |
| Same deals | 12,000 | Archives | 31 | 1 → 22 | 17 → 14 | 0 / 3 |
| Six recovery decks × six sabotage or Stargate decks | 5,400 | Archives | 197 | 10 → 182 | 126 → 150 | 50 / 26 |

In the ordinary sample, 23 of 31 controls immediately installed a different agenda, including all three new losses. In 22 of these 23 cases the alternative was worth at least two points. Through the following Corp turn the recovery line and control averaged almost identical Corp points, Runner points and credits.

The targeted lists include short agendas and omit Stoke the Embers. Nothing was placed into Archives by the evaluator. Of 197 recoveries, 109 scored immediately, 73 scored the next turn and 15 were stolen. The controls lost 136 of those copies to steals. Through the next Corp turn, recovery averaged +0.76 Corp points, −0.62 Runner points and −1.06 credits. Removing enough points to deny a winning Archives steal moved 5 wins to 15 in 23 cases. A one-point rescue leaving other points behind scored in all 15 examples but moved 9 wins to 6. These small groups overlap. The enriched set measures play under pressure and cannot estimate how often that pressure occurs in ordinary play.

### What changed in Hard Skirmish

The last server breached can be misleading. In 139 Mitosis games from `select-lists` and `split-holdout`, 24 wins became losses when Mitosis was allowed. Eight conceded a remote steal on the very next Runner turn, only one a central steal. Six immediate thefts across all 139 games involved a visible Arruaceiras Crew removing Flyswatter. In two games a draw during setup gave Audrey v2 enough grip to break the cover, and the Corp abandoned the install entirely.

We compared three pilots on those 139 games plus 139 more Mitosis games from `fresh-tempo` (48 deals per pairing). The previous pilot won 153 of 278. Accounting for visible answers to a lone layer and following through on committed cover won 160. Adding the central check won 161 (nine gained, one lost versus the original). A broader version that defended any newly concentrated HQ with at least a 50% hit chance won 157. The final policy needs a credible winning steal before giving up tempo. The 228 selected Kakurenbo recovery deals finished with the same 164 wins under all three pilots. The large gain from having Kakurenbo in the targeted comparison above was already available to the previous AI.

### Fresh paired policy checks

Both versions played the same deals against the fixed Hard Runner from `173fe11d`. The first two groups include 18 stock Corps, 20 additional Corp lists and 15 Runners, eight deals per pairing. Both altered lists replace three legal playsets apiece. The recovery group uses 80 fresh deals per pairing. Only the Corp pilot changed.

| Sample | Deals | Previous → new Corp wins | Gained / lost |
| --- | ---: | ---: | ---: |
| Original lists | 4,560 | 2,180 → 2,193 | 16 / 3 |
| Both lists altered | 4,560 | 2,374 → 2,376 | 10 / 8 |
| Archives pressure | 2,880 | 1,867 → 1,866 | 5 / 6 |
| Total | 12,000 | 6,421 → 6,435 | 31 / 17 |

The net gain is 0.12 percentage points. Among games with changed review summaries, the central check gained six wins on original lists, broke even on altered lists, and gained one win under Archives pressure compared with the visible-cover change alone. Most interventions were taking a credit to keep existing ice usable before a conventional score. The comparison against different decklists remains close. These bot games give little evidence of a general change against human opponents.

Adding direct point operations and IP Enforcement changed one line of play and no winners when replaying all 1,000 deals where these operations appeared on the menu.

**Validation.** In a snapshot based on `173fe11d` with just these changes, all 2,221 game and server tests, TypeScript, effect checks, 473 campaign clips, all 12 languages and the production build passed. All 70 release-note checks passed across Chromium and WebKit, including short landscape phones, every iPhone Duo layout, rotation, scrolling, dismissal, focus and mixed input. Four WebKit timeouts under load passed on the full rerun. Physical devices were not tested.

## Pending effects and cold recovery · December 7, 2026

- **Rule coverage** · [CI](tests/checkEffects.mjs) checked 1,559 rule delegations for work that would be lost at a decision. It also exercised two complete games through compressed storage and fresh restores. The [focused tests](tests/server/continuations.test.ts) cover a changed priority policy, Konjin’s sealed bids and nested encounter, and Winchester’s printed consequence after two trace bids.
- **Gameplay** · Compared 30 randomized games and 20 Hard games with manual funding against the prior engine. All 9,961 decisions matched through a cold restore. An additional 14 games with manual timing and payments covered 11,368 decisions. The Front Company case no longer records a nonfinite run cost. Replaying the old engine’s 373 decisions preserved private digests and menus. The rejection and its log now explain the restriction.
- **PostgreSQL** · [82 positions](tests/server/playback.test.ts) required one opening and 81 delta inserts, zero step rewrites and no input keys. The Bun run wrote 76,633 bytes of frames and keys against 244,666 bytes for v2. Converted a 329-position v2 match in a disposable schema, resumed its original offer and continued through the corrected run notice. The [migration tests](https://github.com/PenguinToast/trace-seven/blob/1dba96b2ae6daffa53cbcc8588ea16f456c49f4f/game/tests/server/backfillPlayback.test.ts) also resumed Sprint midway through recycling two cards. The local read-only preflight checked 24 active games, with 11 unchanged offers, 13 refreshed and none blocked.
- **Validation** · All 2,214 Node tests and 34 targeted production Bun tests passed. Running the full suite and build concurrently exposed Bun’s five-second limit for the 82-position database test. It now has a 30-second allowance. TypeScript, voice, 12 languages and the browser build passed. No production data was changed.
- **Release notes** · Passed all 68 emulated layouts above, including every iPhone Duo posture and short landscape phone. In Chromium and WebKit, opened, read, scrolled and closed the notes in English and a rotating second language covering all 12 translations. Checked bounds, occlusion, overflow and the new bullet. The run restriction uses the existing prompt and log UI. The rule and archive tests covered its content. No physical devices were used.

## One history for recovery and playback · December 7, 2026

- **Recovery** · [Restored after every decision](REPLAY.md#checking-an-update) in 30 randomized games and 20 Hard games with manual payments. Across 9,961 decisions, views, private digests and subsequent answers matched uninterrupted native generators. The [nested encounter test](tests/server/continuations.test.ts) also checks both outcomes of a secret Konjin bid.
- **PostgreSQL** · The [82-position test](tests/server/playback.test.ts) recorded one opening and 81 deltas, zero rewrites and no private input keys. Logical writes for frames and keys totaled 87,055 bytes versus 243,412 for v2. Each replica read only the head in a one-move handoff. Cold recovery read each ancestor once.
- **Migration** · Disposable PostgreSQL schemas covered pinned forks, stale replicas, hidden views, retired inputs, rollback across batches and repeat conversion. The [save check](tests/server/checkSaves.test.ts) rejected a mismatched seed and a corrupted ancestor. No production data was converted.
- **Validation** · All 2,207 tests passed. The production Bun runtime also passed 48 targeted tests. Node and Bun generated identical code for 128 modules. TypeScript, the suspended program compatibility check, 473 campaign clips, all 12 language packs and the production build passed. Verified the local server on port 4310, its manifest, HTML, JS, CSS and WebSocket handshake. The local Docker daemon was unavailable. No UI changes.

## Scoring opportunity costs and Skirmish difficulty · December 7, 2026

### What the operation changed

The [first-use comparison](AI.md#measuring-what-a-scoring-operation-buys) replayed 3,600 fixed Hard deals across 16 Corp lists and 15 Runners. Both pilots kept their lists and shuffles. When the Corp used a scoring operation, a second game disabled plays of that title from the same decision onward. This isolates the choice to play it with the card already in the deck. It cannot price replacing its deck slot. Count the first target once per game, including when a second copy of the operation was played later.

| Operation | Games used | Target scored | Same copy scored without operation | Same copy scored both ways, control as fast or faster | Corp wins without → with | Gained / lost |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Mitosis | 57 | 48 | 30 | 4 | 35 → 31 | 8 / 12 |
| Kakurenbo | 104 | 82 | 70 | 54 | 82 → 87 | 9 / 4 |

**Mitosis bought real tempo.** At the end of the following Corp turn or earlier game end, the Corp averaged 1.58 extra points, 5.21 fewer credits, 0.84 fewer cards in HQ and 0.70 fewer ice on HQ and R&D combined. The Runner had gained 0.40 points. At game end the differences were +0.33 Corp and +0.37 Runner points. Nine of the 12 new losses still scored the target. Ten ended on a central, and in 11 the alternative first action was installing ice. For example, in `select-lists/bench-mitosis-spar-weyland/sidechannel/11` the Corp spent down from 13 credits to zero by the time it scored Send a Message, then lost on HQ. The alternative installed Pharos, kept five credits through the same turn and won without scoring that copy.

**Kakurenbo mostly paid for an existing score.** The Corp had 2.39 more credits but only 0.14 more points by the same checkpoint. In 95 games the target was Stoke the Embers from HQ. Only nine recovered an agenda already in Archives, scoring six that the control never scored. Overall, 68 of the 82 successful targets also scored without the operation. In `select-lists/bench-kakurenbo-adv-nbn/nightshift/14` both lines scored Stoke next turn. Kakurenbo left 11 credits versus three and still lost on HQ. All four new losses ended on HQ. A final access identifies where a game ended, without proving that one more layer would have saved it.

**When the AI passed.** Mitosis appeared in 1,453 games. In 446 unused games it passed a rough printed-cost screen and in only two more it earned a positive score but lost to another action. The first screen skips checks for actual stopping power and equally fast conventional installs. Of 1,889 games offering Kakurenbo, 1,592 reached an open board but lacked a relevant target. Another 102 stopped at the budget screen and 16 had a positive play outranked. The observed win changes come from small, selected samples.

**Alternatives tested and left out.** Discounting possible breakers increased Mitosis uses from 35 to 54 in 1,200 deals and displaced 33 ice installs. Wins stayed at 512 (three gained and three lost). Dedicated ambush setups gained three wins in 450 games and lost three on 1,260 fresh deals. Retaining the last useful copy of either operation across 2,400 deals cost 24 ice installs and 125 extra basic credit clicks, with 1,102 → 1,101 wins. More conservative Mitosis rules also failed to repeat. Reserving five extra credits, preferring threatened central defense, or protecting only bare centrals gave 31, 33 and 33 wins against 31. In 82 fresh Mitosis games they gave 45, 43 and 47 against 48. Fixed Hard therefore retains its play thresholds.

### What transfers to other difficulties

[Matched deals against the previous Hard](AI.md#comparing-lower-difficulties) use `ca2040b3` as the baseline. Each seat has two deals per pairing with 15 Runner lists. Corp trials cover 18 stock and 20 additional Corp lists. Runner trials use the 18 stock Corps. Altered samples change three legal playsets on each side. Adaptive starts each game fresh. The final column counts Corp exhaustion for Corp pilots and Runner flatlines for Runner pilots.

| Pilot | Lists | Deals | Wins before → after | Gained / lost | Losses by cause before → after |
| --- | --- | ---: | ---: | ---: | ---: |
| Easy Corp | Original | 1,140 | 371 → 379 | 30 / 22 | 59 → 33 |
| Medium Corp | Original | 1,140 | 420 → 430 | 46 / 36 | 38 → 12 |
| Adaptive Corp | Original | 1,140 | 463 → 483 | 48 / 28 | 31 → 20 |
| Easy Corp | Both altered | 1,140 | 394 → 405 | 26 / 15 | 59 → 46 |
| Medium Corp | Both altered | 1,140 | 450 → 468 | 44 / 26 | 51 → 26 |
| Medium Runner | Original | 540 | 163 → 163 | 10 / 10 | 119 → 116 |
| Adaptive Runner | Original | 540 | 204 → 206 | 11 / 9 | 85 → 81 |
| Medium Runner | Both altered | 540 | 147 → 164 | 27 / 10 | 118 → 108 |

Fixed Hard Corp won 555 of the same 1,140 original deals. Easy keeps only the Corp hand and discard safeguards. Adding income planning in a separate Easy trial gained two wins while exhaustion rose from 29 to 39. Medium also gets own-deck planning and known access costs. In screening, broader Medium Corp defense gained another 23 wins across 1,140 deals but broke even on stock decks and increased stalls with ample credits. Medium Runner results varied across sets, including an earlier altered sample that went from 146 to 138. Easy Runner gained nothing from those tactics in screening. Adaptive follows the current depth. Only fixed Hard sees the opponent list. These trials measure play against particular bots, with limited evidence about human practice difficulty.

**Validation.** On the baseline plus these changes, all 2,210 game and server tests passed. The final AI suite passed all 281 tests, including the non-Skirmish control. TypeScript, continuation checks, 473 campaign clips, 12 language packs and the production build passed. All 70 release-note checks passed in Chromium and WebKit across the responsive matrix, including short landscape phones, all Duo sizes, safe areas and mixed input. Checked the translated text, scrolling, rotation, dismissal and focus in emulation. Physical devices were not tested.

## Dynamic Corp plans · December 7, 2026

[Reproduce the matched comparisons](AI.md#checking-scoring-routes-and-the-income-pivot). Hard played the same shuffle and both open lists against the Hard Runner from `91373eb8`. Only the Corp policy changed. The [20 additional lists](bench/scoringLists.ts) pass deck validation and stay out of player deck selection. All samples use 15 Runner lists. Gains and losses count deals where the winner changed.

| Sample | Deals | Previous Corp wins | New Corp wins | Gained | Lost |
| --- | ---: | ---: | ---: | ---: | ---: |
| 18 stock Corps | 1,620 | 859 | 858 | 0 | 1 |
| 20 additional Corps | 4,500 | 1,874 | 1,903 | 114 | 85 |
| Additional Corps with both lists altered | 2,400 | 1,128 | 1,150 | 53 | 31 |
| Eight Mitosis lists on fresh seeds | 3,360 | 1,455 | 1,458 | 15 | 12 |
| Earlier two-sided Crunchums sample | 2,160 | 1,168 | 1,212 | 82 | 38 |

**Income and scoring.** The two Crunchums variants account for 26 of the 29 extra wins on the additional lists. Neither played Kakurenbo. In the earlier sample, the 298 altered Crunchums deals retaining Fully Operational without Flood the Market moved from 87 wins to 129 (63 gains, 21 losses). Mean final credits fell from 19.1 to 9.0, agenda scores rose from 413 to 506 and exhaustion losses fell from 42 to 22. Returning to defense and scoring after three occupied, iced remotes helped most here. The three other income variants combined moved from 217 wins to 219.

**Alternative routes.** On the additional lists, the six Mitosis-only variants moved from 618 wins to 614. Seven Kakurenbo variants excluding Crunchums moved from 790 to 796. Both operations together moved from 156 to 155. The fresh Mitosis check also had few changed outcomes. These samples show that the Corp can execute the plays. They leave the win-rate effect of either operation uncertain.

**Where the points came from.** Replayed all 161 games in the extra-list sample in which the new Corp played either operation. Winners and step counts matched. Tracked each installed agenda until it left play. Of 57 Mitosis agendas, 48 scored and nine were stolen. The Corp scored 46 on its next turn. Of 112 Kakurenbo agendas, 89 scored, 21 were stolen, one returned to HQ and one was still installed at game end. Only nine started the play in Archives. The other 103 came through HQ for the outside-HQ reward. Counting only eventual scores would miss the cost of passing up an ordinary install.

The first Mitosis policy spent its ice on A Teia’s bonus install and sometimes built another server with a safe scoring window already open. Reserving the ice and checking existing remotes first preserved the option to defend centrals. On the fresh 3,360 deals, adding the existing-remote check to the candidate changed eight losses to wins and one win to a loss. This is a separate comparison from the previous-policy column above.

**Checks.** Ran the suite in an isolated copy of the AI change while unrelated replay work was in progress. Type, campaign voice and all 12 language checks passed. The build covered 859 of 864 rulings, with five documented exceptions. Of 2,198 tests, 2,197 passed together. A local socket reset interrupted one public guest test, which passed on rerun. All 70 release-note checks passed in Chromium and WebKit including short landscape phones, all iPhone Duo layouts, safe areas, rotation and mixed input. Used simulated devices and disposable signed-in and guest sessions. No physical devices tested.

## Changing one deck at a time · December 7, 2026

[Reproduction commands and controls](AI.md#separating-corp-and-runner-changes). Compare `da38428f` and `69076675` with the earlier Hard Runner fixed. The original comparison used different seeds for stock and altered decks. We replayed all four list combinations with the original `tandem-mix` seeds, then repeated the comparison on `cross-check`. All 960 original two-sided game outcomes matched. Both policies receive the correct open lists for each matchup.

| Lists changed | Kikai, 240 original | Kikai, 720 fresh | Crunchums, 240 original | Crunchums, 720 fresh |
| --- | ---: | ---: | ---: | ---: |
| Neither | 89 → 105 | 240 → 285 | 158 → 159 | 449 → 446 |
| Runner only | 97 → 111 | 270 → 302 | 167 → 171 | 510 → 516 |
| Corp only | 84 → 89 | 249 → 307 | 98 → 100 | 338 → 340 |
| Both | 94 → 99 | 280 → 308 | 131 → 132 | 395 → 403 |

The fresh two-sided gain minus the stock gain was −2.36 percentage points for Kikai (approximate 95% interval −7.34 to +2.62) and +1.53 for Crunchums (−0.89 to +3.95). The original Kikai drop on changing just the Corp did not repeat. Both intervals include zero. The experiment estimates transfer across substitutions and deals against one pilot. It cannot establish how a tournament player would exploit these lines.

### Kikai still converts some scoring windows poorly

- In the fresh two-sided sample, exhaustion losses fell from 58 to 24 while HQ losses rose from 116 to 131. Flatline wins rose from 223 to 241 and points wins from 57 to 67. The gain was similar with all five of Phật, End of the Line, Mindscaping, Oppo Research and See How They Run present (115 → 127 in 286) or one or more removed (165 → 181 in 434).
- In `tandem-mix/nrdb92328/adv-criminal/3` the Corp lost Phật, Spin Doctor and See How They Run from its list. Down 4–5 on turn 17, it used Moon Pool to score False Lead, recycling a Fujii that could have won next turn. The Runner won on Jailbreak. Replacing only that first install with Fujii and resuming the new policy won. On 720 fresh pairs, disabling just the search for Moon Pool installs from HQ cost seven stock wins and gained two on altered lists. A blanket ban would miss real scoring lines.
- In the 720 fresh two-sided deals, the Corp had ordinary legal plays for Kakurenbo in 34 games and Mitosis in 30. It chose neither. At that revision deck classification counted both as acceleration and operation selection had no plan for them. A legal offer can lack a useful target. This identifies a coverage gap without assigning the policy difference to those cards.

### Crunchums needs a way to convert income into points

- With both Fully Operational and Flood the Market retained, the new Corp won 338 of 509 fresh two-sided deals. With only the income payoff it won 26 of 94, finished with 19.1 credits on average and scored no agendas on the install turn. Both policies struggled here (25 → 26). Restoring only Flood where that edit passed deck validation changed 21 wins to 47 across the same 73 seeds, with 121 same-turn scores. Card replacements can also shift the shuffled positions of unchanged cards.
- On `tandem-mix/nrdb99046/adv-shaper/4` the Corp filled its last iced lane with Spin Doctor before Fully Operational, continued spreading ice with 19 credits, and lost on R&D with 43 credits. It ended 13 turns holding an agenda with none installed.
- The offline `income-pivot` experiment lets a Corp without a protected-remote advancement payoff return to conventional scoring and defense once three occupied remotes have ice. Against the same Hard Runner on 2,160 fresh altered Crunchums deals (`outside-income`), wins rose from 1,168 to 1,211. All flips occurred on the 298 deals retaining Fully Operational without Flood. Wins rose from 87 to 130 (64 gained and 21 lost), mean final credits fell from 19.1 to 9.0 and exhaustion losses fell from 42 to 21. This comparison starts from `69076675`.
- In a separate control, replacing Hedge Fund with Fully Operational in Advanced HB, Advanced NBN and Undertow moved wins from 176 to 180 in 540 deals. With a majority of five-advancement agendas the same comparison moved from 195 to 201 in 540. The agenda mix changed other effects too, and the NBN build needed four filler cards. The evidence for applying one threshold across archetypes remains weak. The historical experiment ran only in the league.

Validation covered all 269 AI tests, TypeScript, 473 campaign clips, 12 language packs and the production build. The report rejected duplicate games, missing comparisons and mismatched substitutions. The original `PERTURB=1` and `PERTURB=both` produced identical output in a compatibility check.

## Kikai and Crunchums · December 7, 2026

[Reproduce these simulations](AI.md#damage-recycling-and-protected-remotes). Both Corp policies played the same deals against the Hard Runner from `da38428f`, using starting decklists and seat-visible observations. Each targeted sample covers 15 Runner lists. The original deals informed the changes. Fresh pairs and the separate league used different seeds. Gained and lost count flips in opposite directions.

| Sample | Deals | Earlier Corp wins | New Corp wins | Gained | Lost |
| --- | ---: | ---: | ---: | ---: | ---: |
| Kikai original | 240 | 82 | 104 | 36 | 14 |
| Kikai fresh pairs | 480 | 171 | 225 | 86 | 32 |
| Kikai fresh league | 240 | 86 | 106 | 36 | 16 |
| Crunchums original | 240 | 152 | 154 | 10 | 8 |
| Crunchums fresh pairs | 480 | 310 | 313 | 13 | 10 |
| Crunchums fresh league | 240 | 145 | 151 | 12 | 6 |
| Four alternate Corp builds | 720 | 384 | 417 | 65 | 32 |
| Kikai with both lists changed | 240 | 94 | 99 | 30 | 25 |
| Crunchums with both lists changed | 240 | 131 | 132 | 9 | 8 |
| All 18 stock Corps | 1,080 | 570 | 584 | 22 | 8 |

### Kikai

- On the original deals, flatline wins rose from 65 to 79 and points wins from 17 to 25. R&D exhaustion losses fell from 27 to 11 and remote losses from 51 to 35. HQ losses rose from 31 to 33 and R&D steals from 22 to 31. Archives losses moved from 27 to 26. Basic credit clicks with ten credits and an agenda in HQ actually rose from 526 to 550 in losses. The draw changes leave more turns to play, and converting spare cash remains a problem.
- In `asset-holdout-nrdb92328-nightshift-7`, the Corp formerly opened with Mindscaping. It now installs False Lead, installs and rezzes Moon Pool, recycles two See How They Run from HQ, advances once and scores on turn one. It wins by flatline on turn three. Reverting the opening decision alone loses. The same move on turn seven in `docklands-4` cost a win relative to installing Bladderwort.
- In `spar-shaper-1`, the Corp had two credits after rezzing Cohort on turn 15. It kept End of the Line, took a credit and dealt four damage to a three-card grip. The previous policy traded away the operation. On the fresh pairs, reverting only the first changed decision erased 55 of 86 gains and recovered 16 of 32 losses. Other choices can still affect the outcome.

### Crunchums and transfer

- Of 456 scores in the original wins, 377 came on the install turn. Of 88 losses, 62 ended at HQ or R&D. On turn two of `asset-holdout-nrdb99046-docklands-1`, installing Drafter over Spin Doctor before Fully Operational gave a third payout, leaving seven credits instead of five. Reversing the first change lost the game. In `spar-shaper-1` the extra draw and Spin Doctor filled HQ with agendas. Two were stolen on turn six and a third behind one ice on turn seven.
- In the separate league, same-turn scores rose from 401 to 417. On fresh pairs, reversing the first change erased ten of 13 gains and recovered six of ten losses. The net gain is small. A blanket rule against a second empty iced remote gained ten on the original sample and lost 11 on 720 fresh deals. Always favoring Méliès in a tie also gave mixed results. Neither rule shipped.
- Swapping False Lead for Sting gained 17 wins, Cohort for Reaper Function gained eight, Tiered Subscription for Nico Campaign gained six and Spin Doctor for Regolith Mining License gained two. With three playsets changed on each side, gains were smaller. Outside the two target Corps, the stock league gained ten wins across Advanced Jinteki, Advanced Weyland and Blackout. These are simulations against one fixed pilot. Human tournament performance remains unmeasured.

### Validation

All 2,189 game and server tests passed, along with TypeScript, 473 campaign clips, 12 language packs and the production build. The first Chromium pass timed out waiting for the lobby at 375 × 667. A full rerun passed all 68 emulated configurations in Chromium and WebKit, including every Duo layout, short landscape, safe areas, hinges and mixed inputs. Checked opening, reading, scrolling, rotating and dismissing the release notes as a guest and a signed-in player, rotating through the translations. No physical device checks.

## ZomZraft and asset-heavy Corps · December 7, 2026

[Reproduction commands](AI.md#asset-income-and-tag-pressure) · These are matched Hard Skirmish simulations. Each candidate faces the earlier Hard Runner on the same lists and shuffle. The comparison starts at `c0ce536f`. Each policy gets the opposing starting list, its own seat view and its own memory.

### Where the previous Corp lost

- Across the three original ZomZraft sets (120, 90 and 360 deals), the previous Corp update had flipped 34 wins to losses and 23 losses to wins. Of the 34 regressions, 19 ended in R&D exhaustion, six on remotes, four in Archives, three in R&D and two in HQ. The earlier winning lines generated 333 tags from ice over 583 turns. The losing lines generated 170 over 615. Basic tag clears only fell from 200 to 194. Gross asset income per turn was essentially unchanged (945/583 vs 998/615), while basic credit clicks rose from 346 to 413. The Corp finished with 444 credits across those losses, up from 252 in the wins. These totals describe different paths through the same deals.
- **Tag pressure** · In `tag-vault-nrdb92415-snowmelt-1`, turn ten, step 274, installing Virtual Service Agent ahead of The Powers That Be let the Corp put Offworld Office behind it. Four attacks gave four tags that B-1001 spent to end the runs. The Corp scored next turn and won 8–6. Reverting that single choice in the tag experiment lost the game. A non-decoder break still gives the tag.
- **Cash and clicks** · In `corp-review/nrdb92415/depthsounder/3`, turn 19, the Corp had 11 credits, no R&D and Stoke the Embers installed. It cashed out Working Prototype, advanced twice and lost on the next mandatory draw. In isolation, rezzing Wage Workers for two let the third advance refund a click for the fourth and won 8–4. The combined policy took a different line and won 8–4 on turn 16.
- **Resource trashing** · In `conversion-tax-nrdb92415-nrdb98898-32`, turn nine, four agendas were left in HQ. Trashing Eru forced Artificial Cryptocrash into Archives. Passing on the trash instead let the Corp keep the agenda and later win with Freedom of Information. The engine now quotes the additional cards required by the identity and resource together.

### Combined results

| Sample | Deals | Earlier Corp wins | New Corp wins | Gained | Lost |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original ZomZraft sets | 570 | 336 | 429 | 122 | 29 |
| Fresh ZomZraft | 240 | 133 | 172 | 48 | 9 |
| Fresh Prime Time | 240 | 127 | 137 | 16 | 6 |
| Fresh Blackout | 240 | 194 | 197 | 22 | 19 |
| Fresh Kikai | 240 | 82 | 82 | 0 | 0 |
| Fresh Crunchums | 240 | 152 | 152 | 0 | 0 |
| Four alternate Corp lists | 720 | 353 | 385 | 73 | 41 |
| Three playsets swapped on both sides | 600 | 331 | 348 | 42 | 25 |
| All 270 constructed pairings | 1,080 | 580 | 593 | 22 | 9 |

- The new policy recovered 28 of the 34 earlier regressions and gave back two of the 23 earlier gains. In the original 120 deals, accepted optional draw prompts fell from 1,136 to 222 and deck-outs from 17 to three. Gross asset payouts also dropped from 3,201 to 2,852. Across 240 fresh ZomZraft deals, reverting just the first changed choice reversed 15 gains and four losses. In other games, later changes still affected the result.
- The four alternate builds changed one playset each. Prime Time with Virtual Service Agent, Blackout with Federal Fundraising and ZomZraft with Palisade each gained 11 net wins. Kikai with B-1001 lost one. On the two-sided substitutions, ZomZraft gained 20 wins, Kikai gained one and Blackout lost four. The broad stock gain came entirely from ZomZraft on net. Other asset strategies remain an open problem.
- **Experiments left out** · Giving income assets a blanket mulligan exception with at least two assets and at most one agenda gained ten net wins on 900 tuning deals but lost 11 on 810 fresh deals against the combined policy. A blanket reduction in the value of cashing out Working Prototype gained six wins on 180 games then lost six on 300 more. Kept the change specific to a funded scoring line.
- **Checks** · All 2,178 game and server tests passed. TypeScript, 473 campaign clips, all 12 language packs and the production build passed. Release notes passed all 68 emulated configurations including every iPhone Duo size, short landscape, folds, hinges, safe areas and mixed inputs. Checked opening, translations, scrolling, rotation and dismissal. Also imported local JSON and gzip replays and stepped forward and back. WebKit reported a ResizeObserver warning during 540×720 ↔ 720×540 rotation with and without the new action field. Both passed at a fixed size. The other 66 configurations passed the replay walkthrough. No physical devices were tested.

## Hard Corp decisions across decks · December 7, 2026

[Reproduction commands](AI.md#reviewing-corp-losses) · Fixed the earlier Hard Runner and compared the same lists and shuffle for each Corp policy. These are simulated games. The main sample has eight deals for each of 18 × 15 constructed matchups. All loss columns refer to the earlier Corp. The first five show the server of the final steal or a loss to R&D exhaustion. A backlog means the Corp ended at least two turns with two or more agendas filling at least half of HQ. The last column counts losses with at least three turn ends holding an agenda in HQ with none installed, and eight or more credits left at game end. Both signals can overlap.

| Corp group | Earlier wins / deals | New wins | HQ | R&D | Archives | Remote | Decked | Backlog | Waiting with cash |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Fast advance | 169 / 360 | 174 | 51 | 69 | 9 | 60 | 2 | 110 | 37 |
| Fortress | 117 / 240 | 119 | 36 | 53 | 5 | 24 | 5 | 42 | 30 |
| Attrition | 258 / 600 | 276 | 93 | 134 | 21 | 89 | 5 | 223 | 127 |
| Assets | 189 / 360 | 183 | 43 | 32 | 18 | 48 | 30 | 148 | 82 |
| Damage and tags | 204 / 360 | 204 | 53 | 49 | 8 | 42 | 4 | 116 | 73 |
| Other | 146 / 240 | 139 | 11 | 40 | 7 | 36 | 0 | 27 | 28 |
| All | 1083 / 2160 | 1095 | 287 | 377 | 68 | 299 | 46 | 666 | 377 |

Grouped by primary strategy for reporting. Fast advance covers Overtime, Fourth Shift and Prime Time. Fortress covers Switchyard and High Water. Attrition covers Retaining Wall, Glass House, Controlled Demolition, Double Blind and Undertow. Assets covers the three Worlds decks. Blackout, Gene Bank and False Bloom form the damage and tags group. Other covers On the Record and High Rise. Real lists can support several strategies. The pilot never sees these group assignments.

- **Centrals** · Of 664 losses on HQ or R&D only 37 ended at a server without ice. HQ accounted for 49 of 92 losses to Nightshift and 40 of 75 to Sidechannel. R&D accounted for 50 of 80 against the sparring Shaper and 48 of 83 against `nrdb98898`. In `place-study-blackout-docklands-1`, step 17, stacking Virtual Service Agent on HQ spent the credit needed to rez Palisade. Red Team got in and stole Freedom of Information. Taking one credit instead and resuming the original policy flipped the loss. In `place-final-blackout-adv-anarch-0`, step 96, installing Palisade on R&D instead of a remote stopped Finality that turn and also flipped the loss. The Runner had no installed multiaccess.
- **Scoring** · In `window-mirror-adv-anarch-0`, turn nine, the score was 3–3 and HQ held three agendas in five. With eight credits to the Runner’s one, committing Send a Message behind Whitespace and Diviner produced a score next turn and a 9–5 win. The old Corp played Hansei Review and lost 3–8. Early scoring still carries risk. In `window-spar-hb-adv-shaper-2` the Runner installed Self-modifying Code from hand mid-run and found Botulus. In `window-nrdb99046-spar-criminal-0` two basic credits paid for Scatter Field. Both games flipped against the experimental Corp.
- **Archives** · Snowmelt and the advanced Anarch accounted for 42 of 68 Archives losses. Giving spare ice to Archives before sabotage hit gained 54 wins and lost 44 across 432 deals. On 864 fresh deals it gained 95 and lost 111. Archives losses fell from 113 to 105 but R&D losses rose from 106 to 131. Dropped this rule.
- **Rez choices** · On turn seven of `rez-retest-undertow-spar-criminal-2`, step 113, Hákarl 1.0 cost all five credits. The Runner paid four to break it, passed the unrezzed Scatter Field and stole Project Ingatan. Saving three for Scatter Field stopped the run and let the Corp score next turn. With this rule alone, only four of 1,632 deals changed and both wins gained were Undertow. In the combined stock run the rez rule cost one game compared with just the other two changes. In `corp-review/adv-weyland/depthsounder/2` skipping Ballista to rez Afshar stopped the HQ run, but Unity came down that turn and the Runner won later.
- **Combined results** · On the 2,160 stock deals the Corp gained 174 wins and lost 162. It installed 363 fewer ice and rezzed 113 more. Remote losses fell from 299 to 279 and HQ losses from 287 to 274. R&D losses rose from 377 to 382, Archives from 68 to 80 and deck-outs from 46 to 50. Retaining Wall gained 12 wins and Undertow eight. Glass House and On the Record each lost eight. Backlog losses barely moved (666 to 665), and losses with cash left after waiting rose from 377 to 404.
- **Fresh deals** · Across 1,632 paired stock deals including intro decks, 820 lines changed. Wins went from 810 to 845 (137 gained, 102 lost). Reverting just the first changed choice reversed 97 gains and 78 regressions. On the other 64 flips, the revised policy still changed the result after the original first move. On the new sample On the Record gained ten and Glass House gained one. Small per-deck changes are noisy.
- **Different lists** · With three legal playset substitutions on each side, 1,080 matched deals went from 604 to 609 Corp wins (84 gained, 79 lost). The 768 archetype probes went from 355 to 361 (50 gained, 44 lost). The two alternate Corp builds together went from 80 to 78. Neither sample establishes a reliable improvement against unfamiliar lists.
- **Asset decks** · In a separate 1,080-deal check (`SEATS=corp CORP=nrdb92328,nrdb92415,nrdb99046`, 24 paired repetitions, `corp-asset-recheck`), Crunchums gained ten net wins, Kikai lost one and ZomZraft lost five. ZomZraft also lost three net wins on each stock sample and four on substituted lists. On fresh deals, there were losses where saving a credit displaced a Starlit Knight install. Allowing sparse asset decks to place ice for later whenever the route did not get cheaper cost ZomZraft another six wins over 600 fresh deals and gained Kikai seven over 600 (20 repetitions each of `corp-sparse-recheck` and `corp-sparse-verify`). Left that exception out.
- **Validation** · All 2,172 game and server tests passed, including the new scoring, placement and rez decisions. TypeScript, 473 campaign clips, 12 language packs and the production build passed. The release dialog passed all 68 emulated configurations in Chromium and WebKit, including every iPhone Duo layout, short landscape, hinges, safe areas and mixed inputs. Checked English guests and signed-in players rotating through all translations, opening, reading, scrolling, rotating and dismissing the notes. No physical device checks.

## Opening board and deltas · December 7, 2026

- **Writes** · A 289-position starter game produced one opening, 288 deltas and no rewrites. A PostgreSQL trigger counted 319,751 logical bytes in frames and keys. Retained values totaled 321,776 bytes. [CI](tests/server/playback.test.ts) checks the pending row after every move, the parent of a fork and all three replay views.
- **Reads** · A cold writer read each input and board payload together once. Its next move read one head row. Two warm replicas alternated 64 writes and recovered skipped notifications without rereading their common history. Both export formats and an incremental log read each of 139 positions once across batches. At move 256, median local resume was 22.4 ms cold and 0.54 ms warm over 21 trials each.
- **Conversion** · Ran the Bun [migration](REPLAY.md#upgrading-stored-recordings) against 289 mixed legacy positions in disposable PostgreSQL. Each position changed once. The final dry run and repeat apply found zero outstanding rows. Corp, Runner and Both playback matched. [Migration tests](https://github.com/PenguinToast/trace-seven/blob/1dba96b2ae6daffa53cbcc8588ea16f456c49f4f/game/tests/server/backfillPlayback.test.ts) cover the first move after a legacy save, closing spectator access, reported forks and transactional rollback.
- **Validation** · All 2,179 tests, TypeScript, 473 campaign clips, all 12 language packs and the production build passed. No UI changes or production migration.

## Replay reads across replicas · December 7, 2026

- **Handoffs** · With two warm PostgreSQL clients alternating 64 moves, the writer and receiving replica each read just the current step. This removed 63 recursive queries returning 1,055 extra rows. [CI](tests/server/playback.test.ts) also skips notifications to check that catch-up stops at the cached board.
- **Gameplay** · In a separate 82-move run with alternating writers, all 83 positions matched an independent engine in Corp, Runner and Both views. The two clients read 164 step rows and made no recursive queries.
- **Checkpoint policy** · Verified a cold seek, export and backfill with only an opening board on a path longer than the default interval. Repeated the 289-position historical migration in disposable PostgreSQL. All three views matched, each legacy row changed once and the second apply wrote nothing.
- **Validation** · All 2,165 tests, TypeScript, 473 campaign clips, 12 language packs and the production build passed. Verified the updated server on port 4310 including the browser assets and WebSocket handshake. No UI changes.

## PostgreSQL replay writes · December 7, 2026

- **Normal play** · The [CI game](tests/server/playback.test.ts) recorded 82 inserts, zero updates or deletes and three checkpoints. Frames and private inputs totaled 92,225 logical bytes written and 92,869 bytes retained, compared with 252,415 and 252,747 for v2. Each pending position was checked before the next move. Playback, logs, cold restarts, rewinds and reported branches passed.
- **Checkpoint interval** · Compared [six checkpoint schedules](REPLAY.md#postgresql-storage) on a 289-position game. Writing directly with a checkpoint every 32 positions removed 288 rewrites and reduced logical payload writes by 76% compared with the interim v3 writer. The trigger measures row payloads only, excluding WAL.
- **Migration** · Ran the Bun command on 289 mixed pre-v2 and v2 positions in disposable PostgreSQL. The first apply updated each position once. Corp, Runner and Both playback matched. The next dry run found nothing left and a second apply wrote nothing. [CI](https://github.com/PenguinToast/trace-seven/blob/1dba96b2ae6daffa53cbcc8588ea16f456c49f4f/game/tests/server/backfillPlayback.test.ts) also checks interrupted batches, stale offers, live recovery, pinned branches and indexed captions.
- **Validation** · All 2,163 tests, TypeScript, 473 campaign clips, all 12 language packs and the production build passed. An earlier guest-auth socket error did not recur in three focused runs or either full rerun. Verified the local server’s health, HTML, bundles, languages and WebSocket release on port 4310. No UI changes or production migration.

## PostgreSQL replay storage · December 6, 2026

- **Storage** · The [CI game](tests/server/playback.test.ts) used six checkpoints over 82 positions. PostgreSQL reported 95,233 bytes for frames and private inputs together, down from 252,561. The test requires more than 50% savings and checks each archived payload for live menus and prompts. All three perspectives and their logs matched the original live boards across a restart, rewind and reported fork.
- **Upgrade** · A [289-position conversion](REPLAY.md#postgresql-storage) saved about 66% across both columns. Compared every perspective before and after conversion. Repeated both Bun maintenance commands with dry runs around each apply on a disposable database. The final previews had no outstanding work. Tested mixed replicas, locked or changed matches, missing ancestors, a failure after the first batch, old offers, pinned branches and retention.
- **Validation** · All 2,146 tests passed with just the replay changes. TypeScript, 473 campaign clips, all 12 language packs and the production build passed. Verified the local release and served files on port 4310. This storage change adds no new interface interactions.

## Smaller replays · December 6, 2026

- **Round trips and size** · Compared all 289 positions of a seeded starter game in Corp, Runner and Both views. All boards and logs matched after import and re-export. [Measured downloads](REPLAY.md#portable-file-sizes) were 89–90% smaller as JSON and 67–72% smaller after gzip, rounded to whole percentages. These measurements cover one game and exclude database storage. CI compares both sizes and removes the saved menus and input keys before checking playback again.
- **Historical upgrade** · In an isolated PostgreSQL database, removed all 289 playback facts, previewed the backfill, applied it and verified a clean second dry run. Every fact matched live capture, with identical serialized replays before and after the upgrade. Also checked locked matches, stale parents, removed branches, reported forks, ambiguous moves and recovery. No production migration ran.
- **Responsive checks** · Checked local JSON and gzip downloads, importing and re-exporting new and old recordings, translated move browsing, play and pause, stepping, seeking, sharing and revocation, private and guest bookmarks, linked reports, admin replay navigation, puzzle solutions and translated release notes. Each walkthrough passed all 68 [configurations](#responsive-ui-checks), including all ten iPhone Duo sizes, short landscape phones, safe areas, hinges, rotation and mixed input. Checked that old move 3 maps to step 2 after a funding preference and the report still identifies revision 3. Used Chromium and WebKit emulation with disposable accounts. No physical devices were tested.
- **Reruns** · Rebuilt the browser after adding event and server patches, then repeated the entire download and import walkthrough with matching builds. The admin audit stalled closing the last WebKit page of a separate browser context. Closing that dedicated context released the tab.
- **Checks** · All 2,143 tests passed on a disposable PostgreSQL instance. TypeScript, 473 campaign clips, all 12 language packs and the production build passed. Verified the updated HTML, manifest, JS and CSS hashes, language files and WebSocket release on port 4310.

## Room chat and replay choices · December 6, 2026

- **Delayed room updates** · Held one replica at a PostgreSQL receipt lock until a spectator had taken and left the Runner seat on the other replica. Before the fix, one tab produced an extra departure and a second tab could stay subscribed. Both cases now close the old subscription, report each role change once and announce a later visit and departure normally. All five spectator tests passed ten consecutive runs with these assertions.
- **Recordings** · Verified full multi-card captions on export, including both-seats playback from the opposite side. The opponent’s private view still hides the choice. Checked old breaker and trash prices, repeated promotion, ambiguous selections, stale menus, mismatched parent digests and pick limits. The full suite passed 2,130 tests on isolated PostgreSQL. The build and checks passed for all 12 language packs.
- **Responsive checks** · Room rosters and chat notices, localized release notes, and JSON and gzip replay downloads, imports and re-exports each passed all 68 configurations above. Included older text-only imports, short landscape phones, all ten Duo sizes in Chromium and WebKit, fold and safe-area overrides and mixed input. Used browser emulation only. The forced replica delay and historical multi-card fixtures ran in integration tests.

## Hard Runner draw and tag decisions · December 7, 2026

[Reproduction commands](AI.md#replaying-nightshift-and-checking-other-decks) compare the Runner with `0b7a4edd` on the same seed, lists and Corp policy. The first two samples retain the older Corp from the original investigation. The next three use the prior open-list Hard Corp. Each row counts paired deals. The two rechecks informed the policy, so keep them separate from fresh games.

| Sample | Deals | Prior wins | Revised wins | Gained | Lost |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original Nightshift | 108 | 59 | 66 | 8 | 1 |
| Nightshift rechecks | 648 | 351 | 375 | 46 | 22 |
| Fresh Nightshift | 648 | 344 | 354 | 44 | 34 |
| Fresh stock, 272 pairings | 1,632 | 776 | 822 | 112 | 66 |
| Unfamiliar, three legal playset swaps on each side | 810 | 355 | 372 | 52 | 35 |

- **Loss review** · Isolating the previous draw and tag changes on the 648 rechecks produced 312 disagreements. The old move was a draw in 309. Replacing just the first changed action recovered 20 of 37 losses and gave back 10 of 28 gains. Among the changes from drawing to taking credits, 13 lost and three won. Of the 83 losses from the entire open-list change, the new pilot recovered 20. It also recovered six of the original 18 losses. The earlier closed-list Runner had won 72 of 108 and 367 of 648.
- **Replays** · In `nightshift-recheck-c-adv-jinteki-nightshift-3` the Runner drew on the last click of turn one instead of playing Mutual Favor. A larger grip raised the cost of Blood in the Water. In `nightshift-recheck-a-highwater-nightshift-10` it used Jailbreak instead of paying to remove a tag with no resource exposed. Both games flipped to wins. In `nightshift-recheck-b-adv-nbn-nightshift-0` the Runner used Strike Fund before trying to clear three tags with two credits. It still lost.
- **Alternative lines** · On 524 decisions across 184 games with unchecked remotes, delaying one removal gained seven wins and lost 18 with Telework Contract or Red Team installed. With neither exposed and no projected tag damage it gained 16 and lost eight. These probes overlap within games. On 816 stock deals a separate experiment that simply drew for cheap income while broke gained ten and lost ten.
- **Transfer** · Eleven of 17 stock Runner lists gained wins, four tied and two declined. On Foot and the jxue16 Worlds deck lost one and three respectively. In a further 24 deals per Corp against the same open-list opponent (`draw-crosscheck`), On Foot went from 245 to 252 wins in 432 games and jxue16 from 230 to 240. Results are sensitive to opponents and shuffles. These are self-play checks.
- **Coverage** · [Draw tests](tests/ai/runnerDraw.test.ts) cover event density after a discard, funding a full clear, draws on successful runs, grip-dependent scoring and safe remote checks. [Tag tests](tests/ai/runnerTags.test.ts) check resource exposure, an event requiring no tags, unaffordable partial removal and the advancement and credit budget for Orbital Superiority.
- **Validation** · All 2,163 tests passed with disposable PostgreSQL on rerun after a guest authentication test hit a broken pipe. The translated release dialog passed all 68 [responsive configurations](#responsive-ui-checks), including short landscape phones, every iPhone Duo size, safe areas, rotation and mixed input. Checked opening, text fit, scrolling, closing, reopening and focus with Chromium and WebKit emulation. No physical devices were tested. TypeScript, 473 voice clips, all 12 language packs and the production build passed. Verified the manifest, JS, CSS, health check and WebSocket release on port 4310.

## Hard Skirmish with open decklists · December 6, 2026

[Matched comparisons](AI.md#testing-open-decklists) change one pilot at a time on identical decks and shuffles. The stock transfer run compares with `621d8a17` against that same frozen opponent across 272 pairings and six deals each. The unfamiliar run swaps three legal playsets per deck on 270 constructed pairings and three deals each. It compares the same current pilot with and without the opponent list, keeping the opposing Hard AI on open lists. The two seats share deals.

| Sample | Seat | Deals | Wins before | Wins with list | Gained | Lost |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Stock transfer | Corp | 1,632 | 845 | 847 | 29 | 27 |
| Stock transfer | Runner | 1,632 | 787 | 803 | 195 | 179 |
| Unfamiliar | Corp | 810 | 441 | 451 | 15 | 5 |
| Unfamiliar | Runner | 810 | 360 | 359 | 87 | 88 |

- **Sensitivity to the sample** · Earlier tests against the frozen opponent kept public scouting and toggled the list. Over 640 deals from eight decks per side the Corp went from 304 wins to 308 and the Runner from 336 to 334. Over 816 stock deals the Corp went from 454 to 448 and the Runner from 362 to 382. These are self-play comparisons. They do not establish strength against human tournament players.
- **Breaker selection** · In `breaker-transfer-blackout-conduit-2` Mutual Favor fetched Unity on turn one against eight code gates and no sentries. The earlier Runner picked Carmen and lost. Across 810 matched deals, changing breaker preparation and facedown ice estimates together gained 66 wins and lost 51.
- **Scoring windows** · In `open-smc-spar-nbn-depthsounder-10` the Corp left Send a Message behind Ballista. Three credit clicks let the Runner search with Self-modifying Code, install Carmen and break for ten credits total. The revised Corp waited and won. Against two decks with the search tool, accounting for it gained 16 wins and lost 11 across 540 deals.
- **Nightshift regression** · The Runner dropped from 72 wins to 59 in 108 stock deals and from 367 to 351 in 648 more (`RUNNER=nightshift SEATS=runner`, 12 repetitions each of `nightshift-recheck-a`, `-b` and `-c`). On the latter deals, restoring only the earlier draw and tag decisions recovered nine net wins, the earlier facedown ice estimate four and the earlier breaker preferences two. Effects can overlap. The largest draw differences involved taking credits with a thin grip. A first disagreement alone cannot establish why the game was lost. In a separate experiment, drawing against potentially lethal, affordable ice that the rig could not break recovered eight wins here but lost ten across 816 fresh stock deals (`ice-survival`). That rule was left out.
- **Information boundaries** · [List tests](tests/ai/openLists.test.ts) check registered imports, exhausted copies, hidden discards, returns to hand, ambush costs and winning steals. [Runner](tests/ai/openRunner.test.ts) and [Corp](tests/ai/openCorp.test.ts) tests check exposed stops, affordable ice, available memory and one search across a route.
- **Checks** · All 2,154 tests passed with disposable PostgreSQL. TypeScript, 473 campaign clips, 12 language packs and the production build passed. The Skirmish disclosure and release notes each passed all 68 [responsive configurations](#responsive-ui-checks) including short landscape phones, every iPhone Duo layout, rotation, safe areas and mixed input. Checked switching levels, persistence, unchanged campaign choices, translations and release dismissal. Used Chromium and WebKit emulation. No physical devices were tested.

## Hard AI scouting decisions · December 6, 2026

Reproduced all 90 games that changed winners when scouting was switched on in the two original samples. Across 31 Corp losses and 26 gains, substituting only the first unscouted action recovered 12 losses and erased 10 gains. For the Runner the same intervention recovered 10 of 20 losses and erased 7 of 13 gains. The first disagreement is a useful place to examine a decision, even when a later move decides the game.

- **Corp** · In 30 of 31 losses the Corp reacted to a previously seen Finality. Only one Runner held another copy of the relevant event at the first disagreement. Eight losses came against a single-copy Finality that had already been spent. In `read-holdout-nrdb99046-adv-anarch-0` at 6–6 the Corp added Sleipnir to R&D with no agendas left there. Using that ice to build a scoring remote instead won the replay. The new policy takes account of likely availability, play costs, existing defenses and agenda density.
- **Runner** · All nine archetype losses happened while tagged. None of those lists contained End of the Line. Five had Hypoxia. In `read-holdout-spar-nbn-dive-4`, seeing Retribution deterred the Runner from taking Orbital Superiority with Deep Dive. In the stock sample eight of eleven losses involved tags and only two of those opponents had End of the Line in their list. Hard now estimates damage from the relevant operation and limits precautions based only on a tag strategy.
- **Closing a game** · On `read-holdout-adv-nbn-adv-criminal-3` the Runner spent two of four credits trashing The Holo Man, then could not pay Magistrate’s three-credit steal fee. Replaying that position with the new policy leaves the upgrade and steals Kingmaking to win. Separate rules fixtures cover stolen points in Deep Dive, immediate Archives wins, access order and spending surplus credits.

### Matched scouting results

[Run the comparison](AI.md#reviewing-scouting-decisions) against a fixed Hard opponent with each seat evaluated separately. The previous pilot is `a7387b1`. The fixed opponent is also `a7387b1` except on `hidden-reads`, which keeps `55567e9` to reproduce the original games. The last two columns compare each pilot with its own scouting switched off. The middle column compares the full pilots with scouting on.

| Sample | Seat | Deals | Wins before → after | Previous scouting gains / losses | Revised scouting gains / losses |
| --- | --- | ---: | ---: | ---: | ---: |
| read-holdout | Corp | 640 | 315 → 320 | 7 / 11 | 1 / 0 |
| read-holdout | Runner | 640 | 325 → 326 | 6 / 9 | 5 / 7 |
| hidden-reads | Corp | 816 | 439 → 440 | 19 / 20 | 1 / 1 |
| hidden-reads | Runner | 816 | 367 → 377 | 7 / 11 | 16 / 10 |
| scout-transfer · fresh | Corp | 1,360 | 684 → 682 | 21 / 20 | 2 / 3 |
| scout-transfer · fresh | Runner | 1,360 | 676 → 675 | 23 / 11 | 27 / 16 |

On the two original samples the Corp recovered 30 of 31 scouting losses and kept 2 of 26 gains. The Runner recovered 14 of 20 and kept 7 of 13. The Corp’s more selective response changed only 8 of 1,360 fresh deals compared with 141 previously. On those fresh deals the revised Corp won 19 games the old pilot lost and lost 21 it had won. For the Runner the counts were 19 and 20. These results show fewer costly reactions on the reviewed positions and no broad win-rate improvement on the fresh deals. Actual hand and deck contents were used only by the offline evaluator after the choices were made.

**Validation** · All 2,107 tests, TypeScript, campaign audio, the 12 language packs and the production build passed. Verified the English and translated release dialog in all 68 emulated Chromium and WebKit configurations, including short landscape phones, all Duo sizes, display and safe-area overrides, and mixed input. Checked opening, fit, scrolling, rotation and dismissal. No physical-device coverage.

## Hard AI loss review and deck adaptation · December 6, 2026

Replayed all 22 targeted Corp reversals from the [expanded discount comparison](#hard-ai-break-planning--december-6-2026). The 15 losses ended with seven steals from R&D, four from HQ and four from remotes. Five first differences replaced central ice with economy. Four started remotes facing Endurance. Only one of seven losses against the Poison Vial list involved spending a Vial counter after play diverged.

Forcing the old first move and returning control to the new pilot recovered eight losses but erased five of seven gains. Only three losses reversed in both directions when swapping that move between pilots. Across all 187 Corp and 35 Runner stock reversals, agenda-heavy HQ was also ambiguous. It featured at the first disagreement in 43 of 88 Corp losses and 43 of 99 gains.

Two specific failures reproduced. On `extra-discounts-mirror-bench-endurance-2` the Corp priced a route at five credits. The Runner spent one using Endurance and fetching Euler with Simulchip. Accounting for that route recovered the game. In a stock game against Pharos, combining Leech and Audrey v2 saved a card and four credits, avoiding a flatline to Measured Response.

### Matched results

[Reproduction commands](AI.md#testing-deck-and-opponent-adaptation) compare one Hard seat against `55567e9` on the same deals with a fixed Hard opponent. The original stock opponent was `49176e6`, the fresh stock opponent was `55567e9` and both targeted samples used `18e9056`. The targeted decks were Arissana with Endurance and MuslihaT with Poison Vial.

| Deals and seed prefix | Seat | Deals | Wins before → after | Gained / lost |
| --- | --- | ---: | ---: | ---: |
| Targeted · extra-discounts | Corp | 720 | 345 → 343 | 26 / 28 |
| Targeted · extra-discounts | Runner | 720 | 384 → 384 | 11 / 11 |
| Targeted · architect-counterplay | Corp | 720 | 327 → 332 | 30 / 25 |
| Targeted · architect-counterplay | Runner | 720 | 397 → 392 | 4 / 9 |
| Stock · architect-wide | Corp | 1,632 | 854 → 856 | 36 / 34 |
| Stock · architect-wide | Runner | 1,632 | 784 → 785 | 30 / 29 |
| Stock · architect-transfer | Corp | 1,632 | 860 → 862 | 36 / 34 |
| Stock · architect-transfer | Runner | 1,632 | 772 → 792 | 41 / 21 |

On the original targeted deals the Corp recovered 4 of the 15 earlier losses and retained all 7 gains. The Runner recovered 1 of 14 and retained 30 of 31. Other games also changed winners. On stock deals the Corp recovered 10 of 88 and retained 93 of 99, while the Runner recovered 6 of 20 and retained 11 of 15. The targeted sets show no consistent net improvement.

### Piloting different decks

Each row compares the full changes with `55567e9` against eight fixed opposing lists, 30 deals each. The variants keep the same identities as their base decks. In a separate test, enabling the previous deck-style flags raised wins for the asset-heavy list from 13 to 51 out of 80 but reduced wins for the lean HB variant from 31 to 24. Hard now checks the asset supply before spreading out.

| Pilot | Wins out of 240, before → after | Games playing the payoff, before → after |
| --- | ---: | ---: |
| Lean HB with remote payoffs | 61 → 102 | 202 → 205 |
| Asset-heavy Worlds HB | 167 → 168 | 236 → 236 |
| NBN with Hypoxia | 124 → 121 | 144 → 140 |
| Shaper with Deep Dive | 112 → 133 | 38 → 120 |
| Anarch with Chain Reaction | 133 → 152 | 31 → 77 |

Games stealing a set-aside agenda rose from 1 to 99 with Deep Dive. Basic Archives runs fell from 1,399 to 437 with Deep Dive and from 1,320 to 353 with Chain Reaction. The Runner can count a silent success and budget all three runs plus the event.

### Reading the opponent

On the 1,632 fresh stock deals, visible imports left fewer than four possible influence in 300 games for the Corp observer and 168 for the Runner. The Corp recognized a possible repeat multiaccess event in 324 games and the Runner saw evidence of a tag plan in 476. The evaluator found no overcounts against actual deck copies.

With only the new opponent estimates toggled on 640 deals across all 64 pairings, the Corp changed play in 45 games (7 gains, 11 losses) and the Runner in 69 (6 gains, 9 losses). A separate 816-deal stock comparison also gave small declines of one and four wins respectively. Evidence of adaptation is stronger than evidence of a win-rate benefit. A trial prioritizing Archives after seeing a three-central event cost eight wins against Deep Dive and sixteen against Chain Reaction on 240 deals each. That rule was dropped.

**Validation** · TypeScript, campaign audio, all 12 language packs, production build and 2,097 tests passed. In 68 emulated Chromium and WebKit configurations, checked the English and translated release dialog, scrolling, rotation and dismissal, and opening, stepping through, browsing and exporting a Runner replay after an empty Archives run. JSON and compressed imports preserved the successful central. Coverage includes all Duo sizes, short landscape phones, overrides and mixed input. No physical devices were tested.

## Hard AI break planning · December 6, 2026

[Run these comparisons](AI.md#comparing-hard-policies-across-decks) with one Hard seat changing at a time and a fixed Hard opponent. The full comparison uses the pre-review policy at `49176e6`. The discount rows compare with `18e9056`, which already planned Leech. Moving estimates into the card definitions alone changed zero of 66,812 decisions over 272 pairings in both seats.

| Hard seat | Compared changes | Deals | Changed play | Wins gained | Wins lost | Net wins |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Corp | All changes, stock decks | 1,632 | 677 | 99 | 88 | +11 |
| Runner | All changes, stock decks | 1,632 | 188 | 15 | 20 | −5 |
| Corp | Expanded discounts, stock decks | 1,632 | 37 | 7 | 7 | 0 |
| Runner | Expanded discounts, stock decks | 1,632 | 144 | 12 | 13 | −1 |
| Corp | Expanded discounts, two added decks | 720 | 85 | 7 | 15 | −8 |
| Runner | Expanded discounts, two added decks | 720 | 178 | 31 | 14 | +17 |

- **Exposure** · On the stock baseline the Runner had live opportunities to use Leech in 162 games, Botulus in 248, Boomerang in 56 and Devil Charm in 181. The added decks reached Endurance in 152 of 360 games and Poison Vial in 27 of 360. The Runner changed a choice on those menus in 55 and 17 games respectively. Other tools can appear in the same game. The added lists test particular interactions and have a different matchup distribution.
- **Regression review** · On the full comparison, the first change came with agendas in at least half of HQ in 43 Corp wins gained and 43 lost. Replacing a basic credit with a draw preceded 13 gains and 11 losses. In the discount-only stock comparison, switching from a break to discarding a card for strength preceded three Runner gains and four losses. The planner still approximates non-credit costs and partial breaks. The first difference alone cannot establish the cause of a loss. Neither seat showed a clear overall win-rate improvement.
- **Correctness** · Compared the cheapest route with exhaustive allocation in 2,500 synthetic two-layer positions. All matched, including 2,046 with a finite solution. Native tests cover saving a charge, using it when the outer break is unaffordable, a paid or hosted break unlocking Poison Vial, duplicate ice with different marks and host restrictions, and saving Devil Charm for a higher pump cost.
- **Build and browser** · All 2,086 tests passed, along with TypeScript, audio, all 12 languages and the production build. Checked the translated and guest release dialog on all 68 emulated Chromium and WebKit configurations, including short landscape, every Duo layout, safe areas and mixed input. Opening, text fit, scrolling, rotation where applicable and dismissal passed. No physical devices were tested. Verified health, manifest version, JavaScript, CSS and the live release message on port 4310.

## Historical replay translations · December 6, 2026

The [responsive walkthrough](#responsive-ui-checks) passed all 68 emulated configurations with the replay changes based on `55567e96`, browser JS SHA-256 `88516b24d80a6d12fdc5ad8dd5d410ada51e12023e79f3b251520890f139acaa`. Chromium and WebKit covered all 29 sizes, including short landscape phones and all ten iPhone Duo sizes. Chromium also covered folds, safe areas and mixed mouse/touch input.

In each configuration, Match History imported a synthetic v1 file with the original English and a v2 file containing only messages. The walkthrough read the translated Conduit prompt and Hedge Fund credit log, then selected a recorded two-card move that included a comma in one card’s name. The board and the move list showed the same localized choices. Each replay was downloaded as compact v2 and reopened with its original English and upgraded messages intact. All 136 import and export flows passed. The 12 languages rotated across layouts. An earlier run covered Mulligan and Mission complete in both formats on the same matrix. These tests used emulated devices and representative game phrases.

## Hard AI replay review · December 6, 2026

The following results cover the initial fixes through `18e9056`. Nine completed Hard practice games included eight Corp games and one Runner game. An unfinished Runner game was excluded from the outcomes. The six Corp losses gave up 35 of 49 Runner points through HQ, with five final steals there. Those five games all used Precision Design. Some recordings included rewinds. This is a small, matchup-heavy sample.

- **Checks** · TypeScript, language checks, campaign audio and the production build passed. All 2,078 tests passed with three workers after two parallel server tests exhausted the database connection pool. The build was repeated after the final translation edits.
- **Release dialog** · Verified the English guest and translated signed-in views across 68 emulated browser configurations. Checked opening, dismissal, text fit and scrolling in Chromium and WebKit, including every Duo size, short landscape phones, display overrides and both mixed-input modes. No physical-device coverage.
- **Seat checks** · On the recorded menus, the new Corp drew for cover with a hand of four agendas, reconsidered three unaffordable ice installs on a vacant remote and kept enough credits for a defensive upgrade. The Runner could retry the unknown advanced card after Adrian Seis. Native regressions exercise the actual choices, including Malandragem’s bypass. A changed choice on a recorded line does not establish a different winner.
- **Agenda estimates** · Compared the probability of a hit and of winning on the breach with exhaustive enumeration for 22,176 combinations of hand composition, access count and points needed. All matched. Reversing the hidden deck order left the R&D estimate unchanged.
- **Offline coverage** · [Reproduction commands](AI.md#comparing-hard-policies-across-decks) use six deals per pairing for the full library and 20 per pairing for the Leech comparison. The extra Medium check used `SEATS=corp` and prefix `final-reserve`. Each row changes one Hard seat against a fixed opponent. A control with identical policies changed zero decisions on 91 Leech pairings in each seat.

| Hard seat | Opponent | Comparison | Deals | Changed play | Wins gained | Wins lost | Net wins |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| Corp | Hard | All lists | 1,632 | 658 | 98 | 79 | +19 |
| Runner | Hard | All lists | 1,632 | 82 | 4 | 11 | −7 |
| Corp | Medium | All lists | 1,632 | 551 | 66 | 76 | −10 |
| Runner | Medium | All lists | 1,632 | 76 | 7 | 6 | +1 |
| Corp | Medium | Fresh deals | 1,632 | 552 | 74 | 68 | +6 |
| Corp | Hard | Leech only | 1,820 | 127 | 9 | 16 | −7 |
| Runner | Hard | Leech only | 1,820 | 258 | 28 | 17 | +11 |

Across six Leech decks, the Runner was offered Leech during an encounter in 513 of 1,820 baseline games. Its choice in those windows changed in 137 games. Across both seats, Leech changed 1,127 decisions and flipped 70 outcomes. The same deals appear in both seats. The observed gains and losses are too small to infer a consistent win-rate improvement.

## Compact replay storage · December 6, 2026

- **Records and recovery** · `npm run check` passed for all 12 language packs and 473 clips. `npm run build` covered 669 cards and 864 rulings with five documented exceptions and zero missing. All 2,078 tests passed on an isolated PostgreSQL cluster. Coverage included pending choices, historical spellings, reconnect, rewind, private decisions, reported branches, corruption, competing writes and reruns.
- **Migration** · Ran preview, apply and preview again on a disposable database with one text-only and one dual-format position. Verified both stored frames and the move after the upgrade. Removed one redundant indexed label. The two positions grew by 109 bytes overall. The last preview found zero remaining, busy or invalid frames. No bulk migration ran against player data.
- **Responsive checks** · Replay navigation and sharing, file round trips and the translated release dialog each passed all 68 emulated configurations above. This included short landscape phones, every Duo size in both engines, folds, hinges, safe areas and mixed input. Compared JSON and gzip downloads, checked the opponent’s hidden deck order was absent, reopened both plus a text-only v1 file, advanced playback and exported again. Verified version 2 omitted the duplicate decisions, prompts, labels, plain log and raw event text. No physical devices were tested.
- **Reruns** · Two Heist tests read a language file during an edit. A shared database reached its connection limit during server and browser tests. Reran the full suite and the release walkthrough on dedicated temporary databases. All four interrupted WebKit settings cases, including three refresh timeouts, passed on the final build. Verified the local server on port 4310 against the built document, manifest, JavaScript, CSS, release notes and 12 packs.

## Structured gameplay messages and replay promotion · December 6, 2026

- **Automated checks** · `npm run check` covered 1,844 gameplay keys, 2,521 interface and error messages, all 12 language packs and 473 campaign clips. Seven deliberately broken source examples failed the gameplay check. The build and full test run audited projected prompts, choices, logs and change summaries for missing messages, mismatched captions and missing translations. All 2,058 tests passed. The build covered 669 cards and 864 rulings, with 859 passing references and five documented exceptions.
- **Replay migration** · Ran the [promotion command](REPLAY.md#promoting-legacy-recordings) on a disposable PostgreSQL cluster. A dry run found two legacy frames and wrote none. Applying the upgrade changed both. A second dry run found zero remaining, busy or invalid frames. Integration tests covered rewinds, pinned and cleared positions, private choices, unrecognized text, damaged input, concurrent locks and repeat runs. No existing player database was bulk migrated.
- **Responsive checks** · Seven Playwright walkthroughs each passed the 68 configurations above, including short landscape phones, all ten Duo sizes in both engines, folds, safe areas and mixed input. Rotated through the 12 languages across layouts. Exercised settings and release notes, two-seat play and rewind, match log search and card previews, multi-card selection, trace and psi bids, hosted-card choices with duplicate ice, breaking multiple subroutines, split payments, replay navigation and sharing. Used live games and isolated board fixtures. These were emulated layouts without physical device testing or an exhaustive playthrough of every card in every language.
- **Reruns** · Allowed bid labels to wrap and reduced ticket padding after the Russian reveal overflowed by six pixels in WebKit at 720×540. Repeated the full bid walkthrough successfully. An extra Russian run found a shortcut dialog wider than its pane at 951×585 with a vertical fold. Switched the column layout to measure the dialog, shortened the Russian rewind button and verified the live walkthrough in Russian across all 68 configurations. A replay timeout cleared on rerun. The encounter fixture now waits between separate taps and scrolls controls into view before selecting them.
- **Local release** · Restarted the checkout on port 4310. Verified the document, manifest, scripts, styles, release notice and 12 language packs against the new build.

## Gameplay messages and in-game help · December 6, 2026

- **Language checks** · `npm run check` checked 2,506 distinct interface, lesson, gameplay and error keys and all 12 language packs. Verified 136,406 lookups, including the built-in messages. An isolated negative check rejected raw JSX, an untranslated error, a missing server message and a duplicated cost placeholder. The 10,368 ruling and language combinations all had entries. Only the buzzing sound in row 1355 was identical to the source in some languages. No external translation service or local translation model was used for this update.
- **Actions and logs** · The gameplay tests cover every Pelangi subtype, Lycian combination, stealth strength change, counter payment, unavailable target, printed Corp cost for Lampades, top and bottom placement and discard coaching combination. Compared public links and credit amounts for 2,794 log entries and checked 299 recorded decisions per language. Exercised the new choices in the browser with engine-generated decisions in controlled snapshots, opened Tithe from the log, and marked, unmarked and reset required discards. Played a two-seat match, searched receipts, opened cards, rewound and navigated replays.
- **Names and terms** · Checked 7,557 localized names and aliases in search. Verified imports for all 613 cards per language, including both German Gesamtbild cards with printing codes and rejection of an invalid code. Switched between German and Traditional Chinese on a live table. Exercised glossary search, conflicting definitions, card hotspots, translated rulings, optional English text, settings and release notes. The standalone rulebook and its symbols are absent from the build. Both `/rules` and `/rules.html` returned 404, while the inspector retained 864 rulings.
- **Accounts and rooms** · Exercised sign-in errors, recovery, sync conflicts and retry, password controls, bug reports, shared replay retry, local replay import and table restoration. Tested public and full-information viewing links, copying, manual selection, reconnecting, watcher counts and cancellation and confirmation of revocation. Used disposable local accounts and simulated some service errors, clipboard results and connection timing.
- **Responsive checks** · Used the [68 layout and input cases](#responsive-ui-checks) in Chromium and WebKit, including every listed iPhone Duo size, short landscape phones, both mixed inputs, folds, hinges and safe areas. Tested the campaign journal, subtitles, briefing and lessons, deck guides, puzzle solutions, Heist planning and raids. Languages rotated across layouts. These were emulated devices and selected game paths. No physical device or complete campaign playthrough was used for this pass.
- **Reruns** · A 320×568 match walkthrough tried to parse the Simplified Chinese file during an edit. It passed in both engines against the completed file. Seven WebKit fixtures interrupted the initial account request on reload and passed after waiting for it. The replay import walkthrough was corrected to check the localized page title even when compact navigation hides it.
- **Build** · TypeScript, 473 campaign clips, 2,053 game tests and 56 deployment tests passed. Verified both local media generation and a build using the staged manifest. Checked the served HTML, JavaScript, CSS, manifest, release notice, rulings and all 12 language files on port 4310.

## Card names and translated previews · December 6, 2026

- **Printed names** · Completed the image comparison with the 2,093 title strips that also had translated archive entries. Together with the earlier 2,402 strips, this covers all 4,495 localized images. Updated 120 displayed names, including spelling, punctuation, capitalization and subtitles. Explicitly recorded the 626 images whose names match English. Preserved 37 additional unchanged NSG names without images. Regenerating the lookup from the local archive produced the same file.
- **Coverage** · For 613 cards and seven alternate faces in each of 12 languages, verified exactly one title source and checked visible names, prose references and rules. The game supplies 2,682 titles after excluding translated images and text-only names. Of those, 277 retain the original spelling. Checked workshop searches for all 7,440 face names and all 117 archive aliases. Tried importing every front and alias. The two German printings named Gesamtbild still need their distinct English names for import.
- **Gameplay text** · Checked 133,493 message lookups and 22,068 action captions. Compared credit amounts and public links across 2,794 log events and checked 299 recorded decisions per language. Checked that the automatic virus payment and strength reduction stay together in the log, with the target card still linked. Verified the Boomerang, Tatu-Bola and program disposal prompts in each language.
- **Previews and log** · In all 68 [responsive layouts](#responsive-ui-checks), hovered or held cards with English images, read translated names and rules, rotated with details open, compared English text and dismissed the preview. Checked stock localized images, the full and compact match log, recent events, search, card inspection, rewind, replay and multi-card choices. Chromium used touch emulation. WebKit used synthetic pointer events for holds and browser taps for other touch actions.
- **Other walkthroughs** · Exercised the release notice, language switching, deck workshop, deck guides, campaign dialogue, field guide, lessons, puzzles and Heist in all 68 layouts. In Traditional Chinese, 把握良機, 把握時機 and Carpe Diem all found the same card under the printed name 把握良機. Checked localized deck import, original English export and the English disclosure.
- **Regression checks** · The production build, TypeScript, 473 campaign clips, 2,036 game tests and 56 deployment tests passed. The first full run saw one extra spectator departure in the public roster test. All three spectator presence tests passed in isolation and the full suite passed on rerun without code changes. Restarted the game on port 4310. Its health check, document, manifest, JavaScript, CSS, 12 language files and WebSocket release notice matched the local build.
- **Limits** · Chromium and WebKit ran in emulation, including short landscape phones, all ten iPhone Duo layouts, mixed input, hinges and safe areas. Languages rotated across layouts. These checks do not cover physical devices, every possible match sequence or every older recording. The visual comparison covered titles and subtitles. Codex reviewed the game translations by language without native-speaker certification.

## Printed names, card effects and match history · December 6, 2026

- **Printed titles** · Compared the 2,402 card images missing a title in the NSG text archive with their English names. Added 1,776 different printed names across 11 languages, including alternate faces. Russian already had all 77 names in its print set. In Traditional Chinese, the 205 existing titles and 414 additions account for every front and alternate face except B-1001, which also appears on the Chinese card as B-1001. All 613 cards were found by displayed title and set in both Chinese languages. Checked 22,068 combinations of cards, languages and deck diagnostics. Tried importing each of the 613 titles in each language. Only the two German cards named Gesamtbild were ambiguous. The importer rejects the shared name and accepts the original titles, Bigger Picture and Complete Image.
- **Gameplay text** · Checked 133,421 message lookups across all 12 packs and the built-in translations. Checked slots, numbers, card symbols, references, all 14 Heist bonuses and 22,068 action captions. Compared public card links and credit amounts on 2,794 distinct events per language, including 2,653 captured lines, additional historical messages and generated subroutine cases. Checked 299 recorded decisions per language and 1,961 recent changes in short, full and spoken forms. The Traditional Chinese results retained printed codes, initials and variables such as X.
- **Decks** · Walked through the Workshop, deck management, guides and formats in all 68 [responsive layouts](#responsive-ui-checks), rotating through all 12 languages. Searched in English and the selected language, checked translated filters, rules, alternate faces, artwork, the English disclosure, imports, exports and validation. Verified that player-provided names and notes stay as entered. A Traditional Chinese preset search timed out in WebKit at 820×1180. The entire guide walkthrough passed on repeat, including that case. Repeated searches for 迴力鏢 and Boomerang in Traditional Chinese on both engines at 385×571, 568×320 and 1440×900.
- **At the table** · In all 68 layouts, checked card inspection, log links, search in both languages, recent changes, selecting a rewind point, replay controls, multi-card choices, trace and psi payments. Played Overclock into R&D, broke two subroutines with Unity, checked the payment sources, descriptions and expired run credits, and switched languages in the history dialog. The animation checks used projected engine events with a browser harness.
- **Other walkthroughs** · Tested the release notice, language switching, lobby and room setup, campaign dialogue, the field guide, lesson results, Heist and puzzle hints and solutions in all 68 layouts. Repeated the puzzle walkthrough after changing how the game links translated card names.
- **Regression checks** · The production build, TypeScript, 473 campaign clips, 2,035 game tests and 56 deployment tests passed. Restarted the game on port 4310 and checked its health, page, manifest, JavaScript, CSS, 12 language files and WebSocket release notice against the build.
- **Coverage limits** · These are emulated browser checks, including short phones in landscape, all ten iPhone Duo layouts, mixed input, folds, hinges and safe areas. The checks sample play sequences and distribute languages across layouts. They do not cover physical devices, every possible historical log sentence, or every game state. The title review covered name strips, not all text on the print sheets. Trace Seven’s own translations have no native-speaker certification.

## Translation review · December 6, 2026

- **Full wording review** · The earlier pass prioritized 419 prompts. In the follow-up, parallel Codex reviews compared all 122,625 original pack entries and all 9,252 built-in translations with their English sources. Checked the review ranges against each language’s actual keys. This includes the campaign, lessons, puzzles, Heist, gameplay prompts, log messages, card rules and all 767 distinct ruling texts. No external translation service was used.
- **Corrections** · Changed 58,620 pack entries and 523 built-in translations. Added 1,290 translations and removed 764 obsolete fragments and internal SVG identifiers. The game now distinguishes a match from equal psi bids and matching a trace. Iara’s replies in chapter eight and both endings keep their original English lines and audio. Lesson and replay captions retain links to visible cards and servers.
- **Card data** · Reviewed the 2,319 names, 43 rules texts and three aliases stored in the [publisher lookup](README.md#card-translations). Preserved that data and all card images. The inspector labels updated game translations for Cerebral Overwriter, Colossus and False Lead, whose older printings omit conditions or use earlier wording. The review covered text fields only. It did not transcribe or proofread text embedded in the 4,495 images.
- **Catalog checks** · Checked all 132,403 resulting values through the production translator, including placeholder preservation. Compared symbols, numbers and line breaks in each translated card’s current rules. Checked the links and credit amounts in 2,632 projected log entries per language and 22,068 action captions in total. Checked all 14 Heist system bonuses inside combined prompts in each language.
- **Responsive walkthroughs** · Distributed all 12 languages across the 68 [responsive layouts](#responsive-ui-checks) in Chromium and WebKit, including short landscape phones, all ten iPhone Duo windows, folds, hinges, safe areas and mixed input. Switched languages during story dialogue, lessons, live play and replay. Checked the journal and its audio controls, the field guide, the first lesson win, linked cards, log search, secret bids, trace payments, funding, marked ice and servers, the three updated card translations, puzzles and Heist.
- **Navigation and layout** · Checked language detection and recovery, settings, decks, the Workshop, formats, lobby, history and unsent chat drafts. The Russian Heist objective now wraps and passed a repeat in Russian on all 68 layouts. Shortened Skirmish tabs after French overflowed on WebKit at 594×368. Repeated the deck walkthrough on all layouts and in all 12 languages at that size in both browsers. Chromium timeouts in the lobby, history and Workshop passed on retry.
- **Regression checks** · The production build, TypeScript, 473 campaign clips and 56 deployment tests passed. The first game run overlapped with browser tests and exhausted local database connections. All 2,026 game tests passed when repeated separately. Restarted this checkout on port 4310 and verified health, HTML, manifest, JavaScript, CSS, all 12 language files and the WebSocket release notice against the build.
- **Limits** · This is an AI review, without native-speaker certification or publisher approval. Browser coverage used emulation. The walkthroughs do not display every line, branch or card interaction at every size. Some brief animation captions, older log entries and names without a localized printing can still appear in English.

## Localization cleanup · December 6, 2026

- **Language packs** · Compared the 446 removed multiline rule entries in each pack with the live formatter’s output. All 5,352 results matched byte for byte, including embedded blank lines and trailing spaces. The change removed 2,388,161 bytes of uncompressed JSON. Compared 2,632 projected log entries in every language for preserved card links, credit amounts and unresolved slots. Checked 22,068 access, installation and trash captions for printed titles and prices.
- **Responsive walkthroughs** · Distributed all 12 translations across the 68 [responsive layouts](#responsive-ui-checks) in Chromium and WebKit, including all ten iPhone Duo window sizes, short landscape phones, folds, hinges, safe areas and mixed input. Changed languages in settings and in play, tested browser detection, reload, download failure and retry, and checked that slow responses could not undo a newer choice.
- **Lessons and play** · Checked story subtitles and navigation, the journal, briefing, lesson selection, opening steps, the first win and next lesson. Searched the field guide, opened glossary links, flipped ice and inspected card parts. Played Hedge Fund, filtered the log in both languages, inspected a linked card and completed Sprint’s card selection. Switched languages with the replay move list open, rotated, opened export controls and jumped to the last and first moves.
- **Other screens** · Checked puzzle filters, hints, solutions, play and continuation. Checked the Heist map, runner files, collection, guide, loadout, card details, raid start, objective and reward. An initial temporary walkthrough referenced a setup variable outside its scope. Both full walkthroughs passed after correcting the script. Checked localized deck selection and strategies, card search and quantities, format restrictions, library editing and Skirmish setup. Also checked lobby and room controls, history paging, guest access and deadlines. Changed languages with a multilingual chat draft and cleared it without sending.
- **Regression checks** · TypeScript, 473 campaign clips, the production build, 2,022 game tests and 56 deployment tests passed. Restarted port 4310 and verified health, the page, manifest, JavaScript, CSS, all 12 language packs and the WebSocket release notice against the build.
- **Limits** · Browser emulation only. Languages were sampled across layouts. These checks do not cover every choice, campaign branch, card interaction or historical recording. Structural checks cannot establish linguistic accuracy.

## Translated gameplay and campaign · December 6, 2026

- **Coverage** · Distributed the 12 translations across all 68 [responsive layouts](#responsive-ui-checks) in Chromium and WebKit, including short landscape phones, all ten iPhone Duo window sizes, the display and safe-area overrides and both mixed-input profiles. Used isolated local matches and English as a reference.
- **Language and settings** · Changed languages, reloaded, returned to browser detection and checked release notes, sign-in, guest and account settings, card backs, audio, timing and update notices. Simulated an unavailable language file and an invalid one, retried during rotation and checked that a delayed download could not replace a newer selection. All 68 recovery checks passed.
- **Story and lessons** · Stepped through subtitles, switched languages mid-line, returned to a previous line, opened the journal, rotated, skipped to the briefing and inspected the objective, loadout and opponent plan. Started the suggested lesson, peeked at the other hand and opened the full lesson list. Followed the highlighted moves through the first win, changed languages on the outcome, inspected the decisive card and started the next lesson. Also checked each mission’s explanations and deadlines in Chromium.
- **Field guide and decks** · Searched translated terms and card names, checked empty results and glossary hints, opened the guide topics, turned ice faceup, inspected example cards, selected each part of a card and played the opening moves across all nine lessons. Checked translated deck names and strategies, card inspection, English reference text, rotation and selection in guest and signed-in sessions. One Chromium guide tap at 385×609 timed out and passed on retry.
- **Play and log** · Changed language during a match, played Hedge Fund, searched the log by either card name, opened the linked card, and checked different languages for the two players. Selected and inspected cards for Sprint, rotated, completed the shuffle and verified the new game state. Checked 2,632 recorded log entries in every language for intact links, credit amounts and unresolved placeholders.
- **Table chat** · In all 68 layouts, typed a multilingual draft, closed chat, changed language in Settings and reopened chat. Verified the draft, translated labels and placeholder, accessible names, input width and Send button states. Cleared the draft without sending. The chat and game revision stayed unchanged.
- **Puzzles and Heist** · Filtered and searched puzzles, opened hints and solutions, inspected a linked card, watched moves, played and continued. Opened the city map, runner files, collection, guide, raid and loadout. Rotated with gear details open, started a job and checked the objective and reward. Corrected the Portuguese and Russian text that exceeded the available space. Retried a Chromium startup timeout at 1366×768 after waiting for the puzzle library to mount. All 12 languages then passed the search, solution and next-puzzle checks there.
- **Language data** · Checked 1,001 campaign and lesson entries and 351 puzzle entries in each language. Compared the game’s translated rules for 613 card fronts and seven additional faces against the source for numbers, costs, symbols and line breaks. The distinction between published printings and in-game wording is described in [Card translations](README.md#card-translations).
- **Regression checks** · TypeScript, 473 campaign clips, the production build, 2,020 game tests and 56 deployment tests passed. A run that overlapped a language file update saw two checkout versions in the private-report test. Both full reruns with stable catalogs passed. Started the updated server on port 4310 and matched its health response, page, manifest, JavaScript, CSS, all 12 language files and WebSocket release notice to the build.
- **Limits** · These are emulated layouts, with no physical-device or native-speaker review. The walkthroughs sample languages across layouts and game states. They do not exhaust every choice, campaign branch, card interaction, historical log format or typography change. Some wording, particularly supplementary rulings, was translated with an offline model. Voice recordings and the original rules comparison remain in English.

## Languages and translated cards · December 6, 2026

- **Browser and settings** · Used all 68 [responsive layouts](#responsive-ui-checks), including short landscape phones, all ten iPhone Duo sizes, folds, hinges, safe areas and both primary input types. Checked language detection, explicit selection, persistence across reload, reset, release notes, dates, home navigation, account and recovery screens, report dialog, favorites, audio, speed and motion controls. Opened the report form without sending a report.
- **Deck workshop** · Checked both sides, card and identity galleries, list view, search by English and translated names, filtering, sorting, card quantities, deck creation, copying, renaming, deletion, import, export and Skirmish setup. Opened format details, inspected banned cards, checked the translated images and enlarged a print through rotation. Retested Russian labels at 1024×768 and Spanish controls at 568×320 after fixing overflow.
- **Multiplayer and history** · Created rooms, changed sides and language, checked invitations, chat, spectators, consent, ready, launch and leave. Checked guest and signed-in history, paging, filters, resume, replay export and reload. Retested Catalan status text at 320 px. Room titles and player names stayed intact.
- **At the table** · Changed language mid-match without advancing the game. Kept an opening hand, gained a credit, played Hedge Fund and inspected it from the log. Searched by English and localized name, cleared the filter, checked R&D and identity previews, rotated and switched between mouse and touch. In both mixed-input runs, a second browser saw the same play in English with its own card image.
- **Multi-card choices** · Played Sprint in all 68 layouts. Verified the translated prompt and remaining count, inspected a translated card, selected it, rotated on touch devices, added a second selection and shuffled both into R&D. Checked that the server recorded the two-card change.
- **Sources** · Verified 4,495 distinct, decodable 450×630 images against the print manifest and the browser’s hashed media URLs. Each translation has all 77 System Gateway cards. The [coverage table](README.md#card-translations) distinguishes card fronts from additional faces.
- **Regression checks** · TypeScript, 473 campaign clips, production build, 2,015 game tests and 56 deployment tests passed. One spectator presence test saw an extra disconnect event during a concurrent run. All three presence tests passed in isolation and the full suite passed on rerun. Restarted port 4310 and matched health, HTML, CSS, JavaScript, the WebSocket release notice and all 12 translated Hedge Fund images to the build.
- **Scope** · Distributed the 12 translations across Chromium and WebKit emulations, with English as a reference. Did not run every language at every size, exercise every card effect, use physical devices or get native-speaker review. WebKit long presses used simulated input. In that earlier build, lessons, story, voices, rulings and some prompts and log entries still used English.

## Desktop action panel · December 5, 2026

- **Panel and board** · Sampled 27,414 frames across 1,020 changes of action in both seats in all 68 [responsive layouts](#responsive-ui-checks). All 952 changes in panel height animated, with no sudden first-frame movement of the servers, rig or hand. Also interrupted slides with new decisions 57 ms apart in both engines at all five desktop sizes. Credit and Draw stayed in place from the first frame of the turn.
- **Chat and match log** · At 1280×720, 1440×900 and 1920×1080, the divider moved up to 51 px from its chosen split as actions changed. With the fix it stayed within 1 px of the 42% setting while both lists fit. Checked arrow keys, collapse, reset, a focused unsent draft, returning from card details, two discard trays and the next turn. At 1280×600, a long card could temporarily close the log and Back restored it.
- **Crowded servers** · Scrolled to the far end of an eleven-remote board, selected Palisade, canceled, selected it again and installed it on Server 11. All 68 layouts kept the horizontal position within 1 px and accepted the install once. Keyboard selection still focused the first legal destination on the ten desktop and two mixed-input profiles. Six additional checks covered offscreen targets and the two guided Corp installs.
- **Mouse and keyboard** · Played 120 Runner moves by mouse and 168 by keyboard across the twelve desktop and mixed-input profiles, including Pause next, Plan, Cancel, Pass, Respond, break selection and access. Raised the first, middle and last cards with shortcuts visible. Their numbers stayed clear of the hand edge, and hover showed the correct card after touch. Also checked touch at 1180×820 in both engines and on the 1114×720 hinge.
- **Long choices** · At 1280×720 with key hints on, the solo log used to leave both Nico Campaign choices below the visible edge. Rechecked in Chromium and WebKit. Leave and Trash now fit without scrolling, with 18 px to spare. Cataloguer, Time Bomb and Jeitinho could use the full 509 px above the tools while keeping the log button. The rest of each card’s rules scrolled into view. Selecting Cleaver brought the short event list back.
- **Live play** · Played two turns in each of the 68 built-game profiles with isolated accounts. All 136 rapid pairs of Credit or Draw registered. Repeated discards, 48 rotations, 29 manual scroll positions and both mouse and touch input orders. All 11 docked chats kept the draft and focus. Reduce motion skipped the slide. Retested interrupted turns in all 68 layouts and live turn arrivals in six, including WebKit at 540×720. The hand stayed at the lower edge and both buttons were hittable throughout all 18 arrivals.
- **Regression checks** · TypeScript, 473 campaign clips, production build and 2,008 game tests passed. Played the payment sequences at three sizes and all nine lessons at three sizes with motion on and off. Restarted port 4310 and matched health, HTML, both bundle hashes and the WebSocket release notice. Used Chromium and WebKit emulation, including all ten iPhone Duo sizes, short landscape phones, safe areas, folds and hinges. No physical device or hardware frame-rate measurements.

## Mobile action panel · December 5, 2026

- **Corp turns** · Played all 68 [responsive layouts](#responsive-ui-checks) with the locally bundled table and real engine positions outside guided play. Redrew, kept, inspected Palisade, installed it on a new remote, installed an agenda behind it, took a credit and ended the turn. All 408 moves registered once. Tried Back and Credit during the slide and rotated 48 times with a selection open. On nine additional Quick runs, emptied HQ, checked that Hand disappeared and drew again.
- **Runner turns** · Played 680 moves across the same 68 layouts, including runs, encounters, access and waiting for the Corp. Inspected cards during access, panned across servers and turned 48 layouts sideways and back. Checked that Hand and Servers brought the intended target into view without making a move. Tested keyboard focus, interrupting pans by touch, and returning to mouse hover with hand lift and preview in both mixed-input profiles.
- **Panel size** · At 390×844, selecting Palisade grew the panel from 196 to 265 px. Back returned it to 196 px and installing it left 150 px. The toolbar stayed at y=793. At 320×568 the long selection could scroll inside the panel. Checked hint and subroutine changes without a turn change, including on short landscape phones.
- **Motion** · Sampled 27,860 frames across 1,020 changes of action for both seats in all 68 layouts. All 812 changes in mobile panel height animated. No sudden first-frame shift of the servers, rig or hand, including when a prompt closed as ice appeared at 375×667 in WebKit. Mouse-only full-height desktop panels kept their instant sizing. Repeated 112 local changes across eight phone sizes in each engine, checking the controls during the slide.
- **Live turns** · In the built game with isolated accounts and a scripted opponent, played two turns in all 68 layouts. All 136 rapid pairs of Credit or Draw landed without moving more than 2 px. Checked discarding two and three cards, the return to a full hand, and 29 deliberate scroll positions through the opponent’s turn. The toolbar stayed at the bottom on 768×1024 and 820×1180 through discard and confirmation. No panel animation with Reduce motion on.
- **Match log** · In 26 layouts, opened and closed the log 52 times with a discard selected. No selection was lost. On the 17 narrow toolbars, Rewind, Chat, Pause and Menu kept their positions. Repeated both tabletop displays after keeping the log beside the decision. The controls stayed fixed, all 28 panel resizes animated, and the dialog cleared the hinge or crease by 8 px. All 104 tutorial instructions and their highlighted actions still fit on each display.
- **Regression checks** · TypeScript, 473 campaign clips, production build and 2,008 game tests passed. All nine lessons passed at three sizes with motion on and off. An initial session test and a reduced-motion walkthrough timed out during parallel runs. Both suites passed with fewer simultaneous jobs. Restarted port 4310 and verified health, HTML, script and stylesheet hashes and the WebSocket release notice. Used Chromium and WebKit emulation, including all ten iPhone Duo windows, short landscape phones, both input orders, safe areas, hinges and folds. No physical devices tested.

## Lessons two through nine · December 5, 2026

- **Guide fit** · Before the changes, 19 of 104 instructions were partly hidden at 320×568, and 46 needed scrolling to see the whole panel. Checked all 104 instructions across the nine lessons plus nine follow-up selections in all 68 [responsive layouts](#responsive-ui-checks). Every explanation and highlighted action fit without scrolling, including the tag warning at access and the subroutines on the two taller iPhone Duo sizes.
- **Guided play** · Used muted Chromium and WebKit with the locally bundled table and actual engine positions. Played lessons 2–9 through each scripted ending or handoff with Reduce motion on. Across 544 walkthroughs, 7,614 taps and clicks produced all 6,800 expected learner moves alongside 5,440 opponent moves. Checked hand lift and preview after switching inputs in both mixed profiles. Repeated both 669 px wide windows in each engine after adjusting the ice preview. All sizes, safe areas, folds and hinges used emulation. No physical devices tested.
- **Motion** · Sampled 1,050 transitions at 320×568, 568×320 and 390×844 in both engines, including rapid replies 30 ms apart. No abrupt changes to the moving edge, missed highlights or guide scroll. In all 68 layouts, tried the first independent choice in lessons 5, 8 and 9 with motion on and off. All 408 selections worked. With Reduce motion on, each panel reached its final size immediately. Also tried 45 early taps, including 43 while the panel was still moving. All landed on the intended control. Used Chromium for safe areas and an ordinary 667×320 window in both engines.
- **Card details** · Opened Telework Contract, Reality Plus, Tomorrow’s Headline, Whitespace and Seamless Launch in all 68 layouts. Checked 340 taps or clicks, 340 opens with Enter, dialog titles, Escape, focus return, 144 rotations and the next move. Retested the shared Runner hand and Read controls after correcting a cramped label. Verified that Place here and Score both clear Inspect and the counters on Offworld Office in all 68 layouts.
- **Discarding** · In the built game, played VRcation on the last click with motion on and off in all 68 layouts. All 136 taps selected the pictured card. Checked 96 rotations, all four arrivals, the normal single draw and the absence of duplicate cards over the discard tray. Repeated seven tight layouts after adjusting the caption.
- **Checks** · All nine [lesson sequences](tests/audit/lessonSequences.mjs) passed with motion on and off at 390×844, 568×320 and 1440×900. TypeScript, 473 campaign clips, the production build and all 2,008 tests passed. Verified health, the page, both bundle hashes and the Smoother lessons release over WebSocket on port 4310.

## Mobile lesson guide · December 5, 2026

- **Guide size** · At 390×844 in Chromium and WebKit, the guide and tools used 283 px for Keep hand, 140 px for the Corp’s reply and 231 px for Run HQ. The old panel reserved 336 px throughout. Blank space under the run hint fell from 116 px to 11 px. After shortening the agenda explanation, all four opening prompts fit without scrolling in all 68 layouts, including 568×320 and 667×320 with safe areas. Checked the last line of each prompt, opened and closed Explain Offworld Office and chose Steal.
- **Walkthroughs** · Played the guest opening and signed-in Match breakers to ice in all 68 [responsive layouts](#responsive-ui-checks). Checked the Corp’s hand, immediate Run HQ during the reveal, Undo, a second run, card explanations, scoring and switching sides. In lesson four, located Sure Gamble, searched the Field guide, expanded a definition, rotated back, rewound and replayed the move, installed Cleaver and drew a card. Checked 48 rotations per walkthrough, every iPhone Duo size, both folds and hinges, safe areas, short landscape and both mixed inputs. Used muted browser emulation and disposable games. No physical devices tested.
- **Motion** · Sampled growing and shrinking panels, including rapid replies and Reduce motion. Held the moving Keep hand button through release on short landscape phones. Verified that the highlighted card returned to view after turning the phone with the Field guide open and after rewinding. Repeated the handoff to Sure Gamble at 10, 20, 35 and 60 ms between replies across nine phone sizes in both engines.
- **Rapid replies** · At 20 ms between opponent decisions the board could pan to the hand’s previous position. After the final correction, checked 680 ordinary transitions, 340 interruptions and 136 reduced-motion changes across the 68 layouts on a locally bundled table. Sure Gamble landed entirely in view and played in every layout. Repeated selection, rewind and replay against the final server build on eight sizes per engine, including all five previously clipped sizes.
- **Checks** · All nine [lesson sequences](tests/audit/lessonSequences.mjs) passed with motion on and off at 390×844, 568×320 and 1440×900. An earlier simultaneous run timed out during a Conduit tap. Both complete reruns passed. TypeScript, 473 campaign clips, the production build and all 2,008 tests passed. After the final wording change, repeated the build, type and clip checks, all 11 lesson tests and the 68-layout opening walkthrough. Verified the page, both bundle hashes, health and the WebSocket release on port 4310.

## Vector run markers · December 4, 2026

- **Card pool** · Reviewed 613 NSG designs and 56 Heist printings. Eight opportunities on seven cards qualify. [Engine cases](tests/engine/runLimits.test.ts) cover Baklan, Utae, Pressure Spike and Letheia Nisei, including second runs, late installs, manual funding, reinstallation, encounters outside a run and all four viewing permissions. Checked [Alarm Clock](tests/engine/outcomesRunnerHardware.test.ts) only on its own run, [Shred](tests/engine/runnerOrder.test.ts) with Lucky Charm and [S-Dobrado](tests/ui/replayFile.test.ts) with a second bypass in a replay. The Back and Pichação count across the turn.
- **Interaction** · Ran all seven cards on a locally bundled table with engine-generated positions in 68 [responsive layouts](#responsive-ui-checks) across Chromium and WebKit, including short landscape and every iPhone Duo size. Checked 2,720 marker states and placements, 344 hover or hold previews, 408 inspections, 48 rotations and guide search. A second pass covered stacked strips, hosted cards and the live bypass prices on both seats. One dialog close timed out and passed on its isolated repeat. WebKit holds used synthetic pointers. No physical devices were tested.
- **Layout and animation** · Kept the arrow clear of Inspect on stacked copies. On the 1114×720 hinged display the rig now fits its cards instead of clipping them to 32px. Retested the sizing change in 20 layouts including all four folds and both desktop engines. Checked full motion, replay steps, seeking and cancellation at 568×320, 390×844 and 1440×900 in both browsers.
- **Verification** · TypeScript, 473 campaign clips, the production build and all 2,008 tests passed. The first run observed an extra spectator departure. That test passed in isolation and on the full rerun. Read-only recovery passed for 24 local saves, with 11 unchanged menus and 13 refreshed. Verified the HTML, both bundle hashes, release notes and WebSocket version on port 4310.

## Paging through long lists · December 4, 2026

- **Dashboard** · Checked [all five lists](tests/audit/adminPages.mjs) with tied timestamps and three pages. Jumped from both ends of a list, rejected invalid pages, closed the last report on a page and refreshed after new submissions. Opened a private replay and silent live game from page three. Returned to the same row and restored a filtered user directory after paging through an account’s history.
- **Player history** · Used [62 signed-in games and 31 guest games](tests/audit/historyPages.mjs). Checked counts, empty results, clearing search, status filters, canceling a jump, rotation while editing a page number, Back, Forward, reload, replay return and resuming a guest lesson.
- **Other lists** · Paged [personal and public tables](tests/audit/lobbyPages.mjs) separately and removed the last available room on a page. Checked [both deck browsers](tests/audit/deckPages.mjs) for selection, filtering, focus, deletion and reopening on a later page. Verified [puzzle filters and return focus](tests/audit/puzzlePages.mjs), Surprise me and Next puzzle across a page break.
- **Server** · Tested exact counts and deterministic ordering across ties, inserts between page requests, expired games, closure during review, stale page numbers and invalid cutoffs. Rechecked [admin permissions](tests/audit/admin.mjs) and [ordinary replay sharing](tests/audit/replaySharing.mjs).
- **Coverage** · All seven walkthroughs passed all 68 [responsive layouts](#responsive-ui-checks) in Chromium and WebKit emulation. This included short landscape phones, all ten iPhone Duo sizes, safe areas, both fold orientations and mixed mouse and touch. No physical device was tested. An additional pass paired the updated browser with the previous server on all 68 layouts to check Previous and Next without server totals.
- **Checks** · TypeScript, 473 campaign clips and the production build passed. The shared checkout passed all 2,008 tests. Verified HTML, both bundle hashes, the player role and player-only release notes on port 4310. The final admin and replay walkthroughs ran in an isolated copy while engine changes were in progress.

## Once-per-turn abilities · December 4, 2026

- **Coverage** · Reviewed 613 NSG designs and 56 Heist printings. Found 120 limits on 101 NSG cards and 15 live Heist systems. The Artist, Prognostic Q-Loop, Front Company and Sacrifice Zone Expansion each have two. Climactic Showdown leaves play before its delayed effect, and Sudden Commandment checks a condition as it resolves. Neither needs a marker in play. Raid prizes show their reward text without claiming a use of the future hardware.
- **Play** · Broke two Palisades with Makler, spending 3 credits after the refund and 4 on the next break. Used The Artist's income and then its discount. Checked separate copies of Nanoetching Matrix, hidden installs, Padma, Vic, Reality Plus, a scored Cyberdex Sandbox and cards hosted on Hackerspace and Tributary. Tried the middle of three stacked Telework Contracts at 568×320 in both browsers. Only that copy spent its payout.
- **Timing and privacy** · Checked passing a first-time offer, declining a voluntary use, changing zones, blanking identities with Direct Access, hiding a private Q-Loop decision and restoring inactive Heist systems. Crosslink now counts as a click gained during a run for Pichação. Tested both replay seats, including imports without turn markers. All 24 active local saves passed read-only recovery, with 11 unchanged menus and 13 refreshed.
- **Layouts** · Tested the built table in isolated Chromium and WebKit fixtures across all 68 [responsive layouts](#responsive-ui-checks), including short landscape, every iPhone Duo size, safe areas, hinges, folds and both mixed-input profiles. Checked 544 inspections, 228 hover or hold previews, 48 rotations and the field guide. All 7,888 checks of marker placement and accessible descriptions passed in constructed positions. The interactive walkthroughs used representative cards, simulated turn resets and synthetic touch pointers for WebKit holds. No physical devices were tested.
- **Motion** · Fixed overlap with inspection and hosting controls and corrected an identity flash that extended into the header. Checked rapid partial use, full use, reset, reduced motion, replay steps and seeks. The flash never holds up the next action. TypeScript, 473 campaign clips, the production build and all 2,000 tests passed. Verified the HTML, bundle hashes and WebSocket release on port 4310.

## Admin dashboard · December 4, 2026

- **Reports** · Opened the dashboard from Home, searched, cleared and refreshed the inbox, expanded details and opened move 2 of a private game after play had advanced. Checked full information, stepping, jumping to the end and back to the report, flipping, the log, a fresh tab, reload, Back and Forward. Cancelled and confirmed closure, then reopened the linked move from Closed after a rewind. A report submitted after the position was discarded offered the current replay instead.
- **Games and users** · Paged through 23 accounts and opened match history from a name and from Users. Checked private live play, hand inspection, board flips, log updates, leaving and watching through concession. Searched by match ID and played and paused the finished replay with both players opted out of sharing. Checked empty, unavailable, retry, guest, player and revoked-access states.
- **Permissions and storage** · Tested forged requests, revocation on open sockets and retries, silent private viewing across replicas, ordinary spectator counts and notices, guest solo play, reported branches through rewind and compaction, and recording expiry. Upgraded, rolled back to the preceding initializer and upgraded again with a restricted PostgreSQL login in a disposable cluster. The runtime could close reports through the view. It could neither change admin membership nor read descriptions directly from the base table.
- **Coverage** · The [admin walkthrough](tests/audit/admin.mjs) and [ordinary replay sharing](tests/audit/replaySharing.mjs) each passed all 68 [responsive layouts](#responsive-ui-checks) in Chromium and WebKit emulation, including every iPhone Duo size, short landscape phones, folds, hinges, safe areas and both mixed-input profiles. Used disposable games, taps, mouse and keyboard. Checked long names, page overflow and 48 rotations with the close dialog open.
- **Checks** · TypeScript, 473 campaign clips, the production build and all 1,982 tests passed. Verified the updated dashboard shell, JavaScript and CSS hashes, privacy page, database objects and WebSocket handshake on port 4310. No production deployment or physical device testing.

## Switching Heist raid targets · December 4, 2026

- **Reproduction** · In the route planner, switching from Warehouse to an urgent Audit at 768×1024 moved a pin 65 px. Comparing three entrances at 568×320 changed the page height by 141 px. Repeated 102 switches across all four districts in Chromium and WebKit after the fix. The map, pins, Enter button and page height stayed fixed. Checked another 144 rapid switches at the bottom of the page. Only the selected scene was mounted.
- **Live play** · All 68 [responsive layouts](#responsive-ui-checks) passed in an isolated build, including short landscape, all ten iPhone Duo sizes, safe areas, hinges and both mixed-input configurations. Measured 347 switches from the click through the transition. The map, clicked pin, Enter button, page height and scroll positions stayed fixed across 6,646 samples. Checked both motion settings, taps, mouse, keyboard, focus, loot inspection, accessible names, 48 rotations and independently scrolled panes. Entered Evidence room after switching on seven layouts and verified the saved job in PostgreSQL.
- **Integration** · With the concurrent refresh notice included, repeated 62 switches on 11 layouts and opened and closed the guest Warehouse briefing. All passed. TypeScript, 473 campaign clips, the production build and all 344 Heist and UI tests passed. Used muted browser emulation. No physical devices were tested.

## Floating update notice · December 4, 2026

- **Home** · Simulated a changed browser fingerprint during Settings and with a keyboard control focused. The notice left focus and page geometry in place. It stayed at the top during navigation and rotation. On small screens it can cover the header until dismissed. Dismissal survived a reconnect and a trip to Match history, left What’s new unread and kept its Refresh button available. A different fingerprint brought the notice back. Matching or missing fingerprints and server-only changes stayed quiet.
- **In play** · Reconnected during inspection and card selection in a private match. Compared the table and arena before and after both arrivals and dismissal, with no shift beyond 1px. Inspected a raised card, installed Whitespace on HQ and used C for a credit with the notice visible. Refresh restored the same match URL, revision, branch, hand and resources. The next credit worked.
- **Imported replay** · Checked eight board and playback regions for movement. Stepped through an exported five-position match, opened the move list, played, paused and dismissed the notice. Refresh returned to Match history as indicated and the file reopened.
- **Coverage** · All three walkthroughs passed all 68 [responsive layouts](#responsive-ui-checks), including every iPhone Duo size, short landscape, folds, safe areas, both mixed-input profiles and 48 touch rotations. Three WebKit replays passed on retry after waiting for the initial account request before reloading the test page. At 390×844 and 1440×900 in both engines, a stale page stamp and a real server handshake also exercised puzzle search, scrolling, unavailable session storage, dismissal and refresh. Used isolated games and simulated updates in Chromium and WebKit. No physical devices or production rollout were tested.
- **Checks** · TypeScript, 473 campaign clips and the production build passed. The first parallel run exhausted local PostgreSQL connections during one server startup. All 1,972 tests passed with two workers. Verified the HTML, JS, CSS and WebSocket release served on port 4310.

## Printed cards in hand · December 4, 2026

- **Playing** · Checked the opening hand, Corp and Runner turns, the Cover Charge puzzle and a guest Warehouse game. The extra titles were gone, card art loaded and accessible names, costs and inspection controls stayed available. Installed Whitespace, played Sure Gamble, ran HQ and checked 86 jumps between the hand and servers without spending a click.
- **Reading** · Checked the first, middle and last cards for lift and matching previews, keyboard focus, 2 and Escape, touch holds, inspection and Back. The inspected card survived 48 rotations and closing it left the match revision unchanged. All six switches from touch back to mouse raised and previewed the intended card on the first move. Also checked the workshop identity preview and What’s new.
- **Back on touchscreens** · Three WebKit layouts initially left a card raised after a tap on Back. A stationary mouse event hit the uncovered hand. Rechecked six WebKit sizes after filtering that event on touch-only screens. Across 168 touch dismissals in private matches and Heist, none triggered a lift or preview, including six where WebKit sent the stray event over a card.
- **Coverage** · All three walkthroughs passed all 68 [responsive layouts](#responsive-ui-checks) each, including short landscape, every iPhone Duo size, folds, safe areas and both mixed-input profiles. Used Chromium and WebKit emulation with synthetic pointer events for WebKit holds. No physical phone or tablet was tested.
- **Checks** · TypeScript, 473 campaign clips, the production build and all 1,972 tests passed. Verified the served HTML, both bundles and the WebSocket release on port 4310.

## Mouse and tablet support · December 4, 2026

- **Mixed input** · Reproduced Chrome’s report of primary hover, a coarse pointer and two touch points. A mouse still lifted cards after a touch hold. The original installer hid every ⓘ in the ice stack. With touch primary and a mouse attached, a 46px gap closed a lesson definition as the pointer crossed it. Checked both primary devices at all five desktop sizes. The stack stayed inspectable and the pointer could move directly into the definition.
- **Table** · Inspected existing ice, installed Palisade and checked the resulting stack. Inspected cards in both discard trays and confirmed only the three marked cards. Checked held right-click, release away from the card, Control-click and keyboard activation. Opening a dialog on mouse-down could dismiss it on release. WebKit could then inspect a second time on Control-click. Counted inspections on the card face, ⓘ and a card in the Heap, including the next mouse or keyboard action.
- **Focus** · Mouse and keyboard activation of Chat, Reply, Decks and Import focused the field. Taps left focus off the field. WebKit reported a mouse click after a touch press, so these controls now use the initiating pointer. Checked typing after switching inputs, dismissal and draft retention on 48 rotations.
- **Other screens** · Checked hover and selection in the workshop, filters, difficulty menu, history, Heist, card backs, puzzles, card reading and prepared responses. Checked reduced motion, tap and keyboard alternatives. Opened What’s new and verified the new notes fit one pane.
- **Coverage** · All 68 [responsive checks](#responsive-ui-checks) passed, including short landscape, all ten iPhone Duo layouts and both mixed-input profiles. A WebKit hold at 951×585 passed after rotation settled. Three short WebKit discard trays needed scrolling before a second tap. In Chromium a single simulated mouse move after a tap could leave the discard border on the previous card until the next move. Normal mouse travel passed. In the built game all six switches from a touch hold back to the mouse lifted the intended hand card and opened its preview on the first move.
- **Checks** · TypeScript, 473 campaign clips, the production build and all 1,972 tests passed. Verified the local HTML, bundles and WebSocket release on port 4310. Used disposable matches and isolated component fixtures, some with placeholder art. WebKit holds used synthetic pointer events. No physical Windows PC, tablet, phone, software keyboard or native OS picker was tested.

## Mouse hover in hand · December 4, 2026

- **Desktop** · Reproduced the missing lift with the production stylesheet in Chromium. Adding a coarse pointer alongside a mouse prevented the card from rising while the full preview still opened. With the fix, the first, middle and last cards in both hands lifted and showed the right preview at all five desktop sizes, 2560×1440 and 3840×2160. Checked cancellation, resuming mouse movement and switching to a touch hold. At 4K one frame took longer than the initial 100 ms check. Waiting for release confirmed the lift cleared.
- **Switching inputs** · Hovered a card with a mouse, then tapped ⓘ on that card or a different one with motion on and off. Before preserving the raised card through the tap, six of eight taps missed the button. All eight now opened the intended card without a play.
- **Table** · All 37 Chromium and 29 WebKit [responsive layouts](#responsive-ui-checks) passed in disposable two-player matches, including short landscape phones, all ten iPhone Duo sizes, hinges and safe areas. Checked inspection and Back without advancing the game, desktop hover, keyboard focus, number keys and Escape, touch holds and dismissal, and rotation on 48 touch layouts. WebKit holds used synthetic pointer events. These were emulated checks with no physical Windows or mobile device testing.
- **Checks** · TypeScript, 473 campaign clips, the production build and 218 UI and server initialization tests passed. Verified the local HTTP bundles and WebSocket release on port 4310.

## Smart passes and planning a click · December 4, 2026

- **Smart** · A routine Nico Campaign payout from 8₡ to 11₡ left one install decision with Self-modifying Code or Prognostic Q-Loop. A newly funded damage threat, a changed target or discount and an extra draw restored the decision. A quiet two-click start gave False Lead one stop. An ordinary four-click start still stopped at two. A possible Mavirus kept its bluff before a virus payout, including a discount or funding from another root. A format that excludes it and a lone unaffordable slot skipped that bluff.
- **Card pool** · Across 669 constructed positions, one for each registered printing, all 9,992 planned actions matched the ordinary action menu after two passes, including costs, source copies and destinations. Neither the other seat nor either spectator view received the proposed menu. Other combinations of cards and board states remain possible.
- **Keep my pass** · Both seats passed all 66 [responsive layouts](#responsive-ui-checks). Kept Corp and Runner starts separately, checked the mandatory draw and repeat skips, cancelled from either seat and drew a card to renew the stack search. Checked Shift+W, help placement, rotation and cancellation with two remembered starts. The final WebKit check at 385×571 kept the second cancel control clear.
- **Plan next action** · Across 198 two-seat rooms on all 66 layouts, 132 plans played after a pass, 132 were cancelled and 132 expired after the opponent acted. Checked an advance on a hidden agenda, replacing an installed card, a Runner event and a run on HQ. Verified Q, X, Escape, server shortcuts, the shortcut editor, private previews, help and rotation. After dismissing the shortcut editor on a 568×320 touch screen, WebKit could open Pause next help over the credit action. The same sequence passed nine times after filtering synthetic hover.
- **Recovery** · Both seats kept their private plans across a server restart. Changed display keys did not affect the action. A stale discard, a prepared play and a rewind all prevented the queued action. The read-only check reopened 23 local matches, with 10 unchanged menus and 13 refreshed menus. No saves were blocked.
- **Checks** · All 1,972 tests passed with PostgreSQL, along with TypeScript, 473 campaign clips and the production build. Checked What’s new on all 66 layouts. Browser coverage used Chromium and WebKit emulation, including all iPhone Duo sizes, short landscape, hinges, folds and safe areas. Physical devices were not tested.

## Match log payments and run outcomes · December 4, 2026

- **Table and replay** · Checked the two-click payment, five-credit payment and end-the-run branches of Manegarm Skunkworks from both seats, and replayed the click payment. Verified log order, search, card inspection, dismissal, wrapping and retained search on rotation. All 37 Chromium and 29 WebKit layouts passed, including short landscape phones, safe areas and all ten iPhone Duo sizes. Two Chromium taps timed out under load at 382×580 and 667×320 with safe areas. Both passed unchanged in isolated reruns.
- **Sources and visibility** · Checked a manual payment split across run credits, Penumbral Toolkit and the pool, and compared player, spectator and full-information logs. At 320×568 and 1440×900 in both browsers, opened both card links when Lucky Charm prevented Manegarm from ending a run and followed Makler's boost, break and refund in order.
- **Scope** · Used the game engine and table with the history request supplied from each viewer's recorded log. The browser checks used emulated devices with audio muted. No physical devices were tested. The build and database suite ran in a separate copy to exclude concurrent timing changes.
- **Verification** · TypeScript, 473 campaign clips, the production build and all 1,951 tests passed, including the PostgreSQL server suite.

## First visit, rules and table readability · December 4, 2026

- **Home and Skirmish** · Passed all 66 [responsive layouts](#responsive-ui-checks) as guests and signed-in players across the matrix. Tried both tutorial endings, skipping the introduction, all five modes, favorites, keyboard navigation, What’s new, the guest sign-in prompt and the signed-in lobby. Checked both deck names above the sticky controls, deck details, guide and card inspection, changing factions and opponents, switching sides, difficulty, starting a game, reload, Back and Forward, and resuming from Home and filtered history.
- **Slow connections** · Held and released socket messages during startup, dealing and table restoration on all 66 layouts. Start stayed disabled while connecting and dealing. Simulated iOS and Android identification on the touch layouts. The install guide left the first visit clear, appeared after returning from a match and stayed dismissed on reload. The match menu originally kept it from appearing until reload. Rechecked after moving the dialog check to mount.
- **Field guide and workshop** · All 66 layouts passed definition and topic search, example cards, empty results, clearing, returning to an expanded section, nested dialogs and Settings. Checked keyboard focus and Escape on desktop. Both workshop walks passed all 66 layouts, including sorted and filtered browsing, List and Gallery, single results, unavailable cards, changing quantities down to zero and back, switching identities, drafts, fixed decks and nested zoom.
- **Campaign and puzzles** · All 66 layouts passed the 24 opening lines, Previous, journal, deck, briefing, play and return. Checked Daily three, Surprise me, filtering, puzzle 24, rotation, browser history, reload and keyboard focus when an entry leaves the list. At 320×568, 568×320 and 1366×768 in both engines, also checked hints, restart, daily completion and rollover, campaign retry, Heist records, banking and resuming. Used a test peer for later daily solves. For concession checks, waited for the Runner turn after Keep so the AI could finish its move first.
- **Table** · Two more complete walks passed all 66 layouts. In a private room and Cover Charge, inspected hands, played cards, installed ice, ran servers and verified 86 jumps between hand and servers without spending a click. Checked that keeping a hand respects deliberate scrolling, then played the Warehouse opening as a guest, inspected cards and gained a credit. Six targeted disconnect and reconnect runs at 320×568, 568×320 and 1440×900 in both engines passed on an earlier build.
- **Card and lesson checks** · The Chromium [card walk](tests/audit/browser.mjs) passed for all 613 printed cards at 390×844 and 1440×900. Checked inspection, the applicable play or identity action, control widths and follow-up choices. All nine [guided lessons](tests/audit/lessonSequences.mjs) and the animated choice sequences also passed at those sizes and 568×320.
- **Replay sharing** · All 66 layouts passed move links, guest permission, rotation, reload and revocation. Separate encounter edits in the shared checkout interrupted the first run with a missing export. Repeated against the isolated polish changes.
- **Build and files** · TypeScript, 473 campaign clips, the production build and all 1,937 tests passed. In the isolated copy, two file tests initially returned 404 because the game rejects symlinked artwork. Copied the library, checked the size and hash of all 1,969 media assets and repeated the full suite. On port 4310, verified the served bundles and release over HTTP and WebSocket, then opened the notes, inspected Cleaver in the guide and loaded both Skirmish identities with motion on.
- **Coverage** · Each full walk used 37 Chromium and 29 WebKit layouts with taps, pointer or keyboard input, including short landscape phones, all ten iPhone Duo sizes, hinges and safe areas. Checked rotation and return on 48 touch layouts. Three early WebKit loads timed out during concurrent rebuilds. The isolated workshop and combined mode walks passed on rerun. These are emulated checks with muted audio. No physical device, native installation or on-screen keyboard testing.

## Respond between clicks · December 4, 2026

- **Both seats** · In two-player rooms, all 66 [responsive layouts](#responsive-ui-checks) passed. Used **Respond** or **Shift+Q** 264 times, with and without a play. Confirmed the second No Free Lunch and rezzed the second Nico Campaign at each size. Checked both orders of play, **Pause next**, bluffing with an agenda and shortcut help. The server rejected 462 stale moves. What’s new opened and closed at every size.
- **Coverage** · Tested 37 Chromium and 29 WebKit layouts, including short landscape phones, all ten iPhone Duo windows, hinges and safe areas. Rotated and restored both seats on 48 touch layouts. On the combined build, closing shortcut help at 568×320 in Chromium and pressing **Pause next** at 669×902 in WebKit timed out once each. Both passed on retry and in three repeats of the original walkthrough. Used emulation with taps, clicks and keyboard input. No physical device testing.
- **Card pool** · Across 4,806 setups covering all 613 printed cards, 337 direct plays matched both an explicit first pass and choosing the same play after **Respond**. These included rezzes of 93 cards and paid abilities from 12 Corp and 13 Runner sources. All 35 follow-up cases matched through 61 further decisions. These fixtures cover the multiplayer pool and a sample of board states.
- **Recovery** · The [room tests](tests/server/paidResponses.test.ts) checked simultaneous inputs, hidden choices, rewind by agreement, restart and replay. Four prior recordings kept the same frames and digests before and after the active player passed or rezzed. Read-only checks on both engines reopened 23 active saves with the same result, including 13 refreshed menus.
- **Checks** · TypeScript and 473 campaign clips passed. The isolated build using a staged manifest lacked local rules icons. The full production build generated them and all 1,937 tests passed.

## Drag and scroll · December 4, 2026

- **Table** · Both seats passed all 66 [responsive layouts](#responsive-ui-checks). Checked taps, swipes, wheel scrolling, held previews, legal drops, interruptions and canceled edge pans. Sweeping across R&D or scrolling with the button down no longer started a run. After scrolling under a held card, the highlighted server matched the drop. Confirmed three discards from eight cards for each seat in each layout.
- **Choices and replays** · Across all 66 layouts, reordered R&D and turn-start abilities, canceled drags, inspected cards, filtered a 14-card list, confirmed multiple selections and completed consecutive Cultivate choices. Held a handle at the edge through the end of 30 deck lists and 58 turn lists. Browsed a 93-move replay, used the turn filter, scrubbed, selected moves and returned to Latest. Checked both stacked folds for clipped controls.
- **Workshop and dialogs** · All 66 layouts passed repeated List and Gallery switches deep in the catalog, quantity changes, new searches and filters, settings sliders, backdrop scrolling and dismissal, guide previews, and the compact chat panel or desktop divider. A rapid scroll could leave a definition over the guide. After the fix it closed in all 70 repeat trials. Also checked scroll restoration in Puzzles, Campaign and Heist at 320×568, 568×320 and 1440×900 in both engines.
- **Chat** · Checked opening at the latest message, reading older messages, jumping to unread replies and following new messages in lobby, room and table chat across all 66 layouts. Canceling a divider collapse kept the reading position and unread count. All 30 repeated desktop openings passed. One rapid-jump stress run timed out clicking the unread count at 1280×720 in Chromium. That layout passed six repeats per engine, three with scripted scrolling and three with the wheel, with eight immediate follow-up messages per run.
- **Coverage** · 37 Chromium and 29 WebKit layouts included short landscape phones, every iPhone Duo size, hinges, safe areas and 48 touch rotations. Used taps, Chromium touch drags and pen emulation, and desktop mouse, wheel and keyboard input. Mobile WebKit used taps with mouse drags or scripted gestures and scrolling where needed. No physical device, trackpad or native iOS Safari testing.
- **Checks** · TypeScript, 473 campaign clips, the production build and all 1,935 tests passed.

## Keyboard play · December 4, 2026

- **Full games** · Played seven complete games by keyboard at 1440×900, then repeated two at 594×368 with motion on. All 787 decisions (292 Corp, 495 Runner) matched the expected actions and payment plans without falling back to Tab. The repeat used the same choices as the desktop runs.
- **Priority and runs** · Two signed-in seats passed all 66 [responsive layouts](#responsive-ui-checks) in isolated rooms. Tested private preparations with up to ten options, requests between clicks, cancellation during a search, Pause next, both approach shortcuts, rez, jack out and partial breaks. **W** stopped at live Runner subroutines. **Shift+S** let them fire. **F** spent nothing with two eligible copies of Carmen. Checked the printed numbers after a break and both seats’ Respond buttons after fixing a cramped turn status. One 720×540 WebKit case passed on retry after the check waited for the visible movement prompt before pressing **Q**.
- **Turns and navigation** · Across the same 37 Chromium and 29 WebKit layouts, verified 990 moves and both discard paths, including a four-card discard from nine in HQ. Checked hand review, board actions, installs, unavailable servers, chat, browser commands, held keys, input composition, changing bindings, turning them off and reloading. Tested 1,366 saved key maps with swaps, cleared keys and conflicts. All 36,882 existing assignments survived. Conflicting new keys stayed unbound.
- **Choices** · All 66 layouts passed card search, filtered positions, arrows, inspection, consecutive picks, unavailable cards, and confirming a selection in the picker or on the board with default and remapped keys. Separate live room checks at each size covered Edit order, opening the payout list, collecting combined income, Winchester trace bids, a custom Runner bid and What’s new. A final pass verified that holding Enter kept the shortcut editor open and clearing **S** preserved printed numbers beside the action keys.
- **Coverage** · Included short landscape phones, all ten iPhone Duo windows, hinge and safe-area overrides and 48 touch rotations. Used browser emulation with keyboard input and taps or clicks. Physical devices and on-screen keyboards were not tested.
- **Checks** · TypeScript, 473 campaign clips and the production build passed. One concurrent suite reported an extra spectator disconnect event. All three presence tests passed in isolation and all 1,935 tests passed on the full rerun.

## Prepare a response · December 4, 2026

- **Table** · Both signed-in seats in live rooms passed all 66 [responsive layouts](#responsive-ui-checks) on the final browser build. That covers 37 Chromium and 29 WebKit cases, short landscape phones, every iPhone Duo size, hinges, safe areas and 48 touch rotations. Prepared, replaced and cancelled paid abilities, rezzes, passes and requests. Checked Escape, keyboard activation, **Pause next**, both outcomes of **Ask on rez**, a fresh Arissana decision, selecting the second Stoneship in a six-choice menu and cancelling during a private Self-modifying Code search. No ordinary menu needed scrolling to reach an option when first opened. Dense menus scroll. These checks used emulation. No physical devices were tested.
- **Design** · Moved Pass and Ask above the card list, kept the privacy label together and gave the open list more height on portrait phones. Checked the selected card outline, lock animation, focus return and cancellation in Chromium and WebKit. Reduced motion suppressed the new animations. The later engine change for an unrelated rez was exercised separately in the local two-seat table.
- **Card pool** · Compared 558 Corp preparations with ordinary decisions across all 93 ice, with and without Arissana. In 1,116 Runner cases, the Corp could rez the approached ice directly or rez Nico first. All 558 actual ice rezzes gave the Runner priority, all 558 declines stayed quiet and no request carried to the next ice. Another 93 cases cancelled after Nico. In 227 turn-window setups, 119 rezzes and 19 paid modes matched ordinary execution. Ten pumps available only with manual timing would expire immediately and stayed out of Prepare.
- **Privacy and pacing** · Checked 195 facedown roots, 93 ice and 79 programs against bluff controls. The [engine tests](tests/engine/preparedResponse.test.ts) cover interruptions, payment, exact copies and the approach shortcuts. [Undo](tests/engine/rewind.test.ts) treats a prepared off-site bluff like a real threat. The [room tests](tests/server/preparedResponses.test.ts) cover private updates, races, restart, rewind, spectators and replay exports. With no preparations, 160 seeds from 721100 played both with and without shortcuts matched `a47c5f0` over 58,401 decisions, 58,721 frames and 16 replays. The comparison excluded only the new private menu and selection fields.
- **Recovery and build** · Read-only checks reopened all 24 active saves and verified all 1,305 positions in active and finished games plus 668 frames in ten closed Heist exports. TypeScript, 473 campaign clips, the production build and all 1,934 tests passed.

## Keeping the Runner’s pass between ice · December 4, 2026

- **Both seats** · In the [six-ice test](RUN_AUDIT.md#remaining-passes-with-both-shortcuts--december-4-2026), Arissana needed one separate paid pass, down from six with the previous shortcuts and seven with ordinary play. The Corp kept all seven stops. The Corp saw the same board and decisions with Hush or only events in grip. A Project Yagi-Uda swap let the Runner decline to jack out and install Hush on Diviner. With Mitra Aman active, all six approach triggers still interrupted the shortcut.
- **Card pool** · Compared ordinary play with a kept pass in 265 constructed positions. Used all 93 supported ice both rezzed and unrezzed, then all 79 supported programs in grip. Checked all 93 rezzes, including Bloop with Pulse available, and 66 eligible **Rez & pass** choices. Changed ice, server, position, rez state, targets, options, manual timing and late holds all stopped the pass. The [engine](tests/engine/approachPass.test.ts) and [room](tests/server/approachPass.test.ts) tests cover a changed install offer, a real Corp play, private history, restart, Undo and agreed rewind.
- **Simulations** · Compared with `936480f` over 46,246 runs in 2,400 scripted games starting at seed 721100 and 400 Medium games using the first 400 seeds. Of 2,670 Runner shortcuts, 2,653 passed immediately and 17 kept the pass across a Corp decision. Paid passes fell from 57,870 to 57,853 in total, affecting 14 games. All winners and non-pass action hashes matched. A separate 160-game comparison without shortcuts matched all 29,584 decisions and eight replays.
- **Table** · Live two-seat rooms passed all 66 [responsive checks](#responsive-ui-checks) across 37 Chromium and 29 WebKit layouts, including short landscape, all iPhone Duo sizes, folds and safe areas. Verified all three shortcut tooltips at each size, a plain Corp pass, a fresh rez reopening Arissana, the final server approach and a late **Pause next** after agreed rewind. The hold survived rotating sideways and back in 48 touch layouts. Actions used taps, clicks or Enter. WebKit long presses used simulated pointer events. No physical devices were tested.
- **Recovery and build** · Matched 2,278 earlier input digests. Resuming at each of 92 previous interruptions kept the original Runner prompt. The corresponding new saves kept the pass. Read-only checks accepted all 24 active saves, 1,305 active and finished positions and 668 frames across 10 closed Heist exports. TypeScript, 473 campaign clips, the production build and all 1,916 tests passed.

## Card-defined Smart timing · December 4, 2026

- **Card pool** · Compared with `d8ed19a`. Varied each of the 669 registered pieces in synthetic Stoneship, advancement and purge checks. All 709,504 charge, draw and advancement comparisons and 85,632 purge comparisons matched. These are checks of timing predicates, including inactive and scenario pieces. They do not imply that every synthetic position is legal.
- **Public information** · Matched 122,880 bluff decisions across formats and 24,576 checks of actual rez timing. Facedown test objects threw on access to their identity. Another 847,728 comparisons covered funding, emergency cash, root triggers and the program pool, with HQ restricted to its length in damage checks. Matched 8,320 forecasts of redirects, replacement breaches, follow-ups and access expenses.
- **Game behavior** · The [remaining passes audit](RUN_AUDIT.md#remaining-passes-with-both-shortcuts--december-4-2026) used the existing two shortcuts. Before and after this refactor, all 2,400 scripted-policy traces and 400 Medium traces matched byte for byte, including the shortcut results and hashes of non-pass choices. A separate [paired run](fuzz.ts) compared menus, frames and recovery digests across 29,584 decisions in 160 games starting at seed 721100, with eight replays.
- **Recovery and build** · All 1,912 tests, TypeScript, 473 campaign clips and the production build passed. Read-only recovery accepted all 24 active saves (11 unchanged menus and 13 refreshed), all 1,305 positions across active and finished games and 10 closed Heist exports with 668 frames. No game UI, timing policy or save format changed. The responsive game walkthroughs below were not rerun for this engine refactor.

## Consecutive Smart passes · December 4, 2026

- **Runs** · On three freshly rezzed Palisades, **Approach & pass** reduced separate Runner passes from seven to four with either Hush or only events in grip. All three rezzes reopened Arissana. A fresh install let Malandragem bypass the inner ice and gave the Corp another Yagi decision. **Rez & pass** saved all three immediate Corp follow-ups. Ordinary rez kept the swap available. Checked manual stops, intervening decisions, Mitra Aman, GameDragon Pro and Chromatophores.
- **Bluffs** · With six rezzed ice and a facedown root, Project Yagi-Uda went from 13 Corp passes to seven. M.I.C. went from 19 to 13, keeping all six post-break choices. Compared Diviner and Hedge Fund in HQ. Starter and Boosted skipped three impossible Prāna bluffs. Checked the early Mitra and damage windows against the announced room format, including rooms using a constructed Gateway identity.
- **Between turns and clicks** · Stoneship with Self-modifying Code took two passes before the first Corp action with either Nico Campaign or Offworld Office, down from five and four. Flower Sermon with Q-Loop went from six passes to two over three credit clicks. Revealing R&D stayed quiet. Hyoubu showing the Runner's stack reopened Q-Loop once. False Lead with Fermenter kept the two-click warning and dropped the one-click repeat. One and two copies of No Free Lunch both reached 8₡ in time for Measured Response.
- **Simulations** · Sampled legal Open decks at seeds 721100–723499, rezzing approached ice and taking a full break when available. Counted separate paid passes, excluding jack-out decisions. Compared with `903e2f3`, 2,360 games had matching non-pass choices. Those fell from 48,653 passes to 47,950 with ordinary controls and 45,730 with shortcuts. The other 40 followed different lines and are excluded from that comparison. With the new rules all 2,400 games matched with and without shortcuts. The shortcuts saved 2,104 Runner and 382 Corp passes, with nine interrupted attempts. The 117 Arissana games saved a median of 11 passes. The figures describe this simulated play style.
- **Repeated menus** · Across the 2,400 games, repeated Runner response menus with the same modes during a Corp turn fell from 88 to one. Q-Loop alone went from 62 to zero. In the remaining case Bladderwort reduced the grip to one, then Petty Cash took the Corp from four to six credits. The new Measured Response threat warranted the second Stoneship decision.
- **Table** · Both signed-in seats used the shortcuts in live rooms on all 66 [responsive layouts](#responsive-ui-checks) with isolated local database schemas. All 37 Chromium and 29 WebKit checks passed, including short landscape, every iPhone Duo size, hinges and safe areas. A second pass with the engine and table in memory covered the normal alternatives, bypass, Quick Play, desktop keys, timing settings, review and spectator controls, reconnection and rotating both selections sideways and back. Some long presses used synthetic pointer events. No physical devices were tested.
- **Recovery and checks** · Replayed 102,170 inputs from the previous build across all 453 sampled games with a changed timeline. The recovery digest matched after every input. All 24 active local saves passed, along with 1,305 saved positions and 668 closed Heist frames. TypeScript, 473 campaign clips, the production build and 1,912 tests passed. The guest sign-in test saw a connection reset on the first run. It passed in isolation and on both full reruns. Another 1,200 Smart and 250 manual games completed without errors.

## Responding between clicks · December 4, 2026

- **Card pool** · Compared the waiting seat’s responses with the legal paid abilities and rezzes across 22,428 constructed positions covering all 613 public designs and 14 profiles. All 1,541 offers matched, with distinct keys for copies and modes. A separate table check across all 669 cards, including Heist, found a path to each of the 141 distinct choices it produced. These checks sample board conditions and do not resolve every effect.
- **Priority and privacy** · Checked a carried Stoneship pass, both No Free Lunch modes, Spin Doctor, two copies of Nico Campaign and asking without a card. The other seat saw the same request for a bluff and a selected play. A facedown agenda and asset gave the Runner the same view through a draw. Checked interrupted selections, stale requests racing a click, free Undo, a server restart and resuming with the intended copy.
- **Table** · Passed all 66 [responsive layouts](#responsive-ui-checks) in muted Chromium and WebKit, including short landscape phones, all iPhone Duo sizes, folds and safe areas. Two signed-in players in a live room used a Runner ability and rezzed the second Corp copy without spending the active player’s click. In-memory matches also covered Quick Play, card review, requests and passes from both seats, interruptions, desktop shortcuts and 48 touch rotations. All browsers were emulated. No physical devices were tested.
- **Pacing and checks** · With no requests, 1,200 Smart games and 250 manual games starting at seed 721100 matched the prior decision totals of 212,858 and 155,982. All games and 73 history replays finished without errors. TypeScript, 473 campaign clips, the production build and all 1,890 tests passed.

## Retiring the save converters · December 4, 2026

- **Recovery** · Reopened all 1,305 positions on the playable branches of 24 active and 25 finished local games in a read-only transaction. Each parent and resulting private digest matched. At the 24 active heads, 11 prompts were unchanged and 13 refreshed. None were blocked. Discarded branches and production data were outside this check.
- **Playback** · Exported the Runner view of all ten closed Heist games in memory and checked all 668 recorded frames. Exercised the three stored rule instructions separately with [engine tests](tests/engine/recordedRules.test.ts). The local playable branches contained no examples of those instructions.
- **Server** · All 32 tests in the Bun integration group and all 56 deployment tests passed. These checks used local processes and disposable fixtures.

## Passing after discard · December 4, 2026

- **Pool and privacy** · Stoneship Chart Room and No Free Lunch were the two cards with matching Smart decisions across the turn boundary in the tested profiles. Substituted all 312 Corp non-identity cards for the mandatory draw with Stoneship, with tagged No Free Lunch and with both plus a charge target. All 936 Runner views matched their respective controls. A routine credit click kept the pass.
- **Fresh decisions** · Checked a skipped discard window, timing overrides, a new install opportunity, turn-start damage, a score before or after the mandatory draw, improved draw and tag-removal effects, changed tag counts and enough credits for lethal damage. Hidden End of the Line and Hedge Fund gave identical timing. Tested older histories and reloads with a pending pass.
- **Pacing** · With 1,200 games starting at seed 721100, the sampler saw seven eligible handoffs. Four carried the pass and three reopened a decision. The small sample cannot establish a typical rate. Across the games, explicit timing menus went from 27,936 to 27,881. Paths diverge after changed choices. Smart and 250 manual games finished without errors, including 73 history replays.
- **Table** · Passed all 66 [responsive layouts](#responsive-ui-checks) and 48 touch rotations, including short landscape phones, every iPhone Duo size, fold directions and safe areas. Passed on Stoneship, took a quiet Corp credit and drew after Hypoxia. In a separate game, drew before a newly rezzed Reaper Function and survived with one card. Used muted Chromium and WebKit with in-memory matches. The forced six-to-five discard was checked in the engine. Physical devices and live room traffic were outside this walkthrough.
- **Checks** · All 1,893 tests passed on the full rerun. The first run saw an extra spectator presence event. All three spectator tests also passed in isolation. See the [priority shortcuts](RUN_AUDIT.md#combining-two-choices) for the follow-up on combining decisions.

## Smart timing and bluff windows · December 4, 2026

- **Pool** · Checked all 613 designs across 14 constructed profiles and nine windows, plus all 56 Heist printings. All 802 direct board comparisons passed. Project Yagi-Uda, Arissana and Vladisibirsk gave the same public opportunity across 312 HQ cards, 251 grip cards and 141 compatible root cards respectively. Tests also cover empty hands, spent uses and rewind eligibility.
- **Outcomes** · Matched the targeted If able results for all 17 additional access sources, three Heist bonuses and the controls. Replacing hidden Bellonas with operations preserved the pre-access timing. Exercised redirects, pre-encounter defenses, standalone encounters, charge, damage, paid installs, purge and saved response passes. Checked 2,124 turn-start pairs across two profiles.
- **Pacing** · With 1,200 games starting at seed 721100, explicit timing menus increased from 26,517 to 27,936, or 1.18 more per game. Combined action menus are excluded. The counter forwards the earlier ice pass to the approach window. The same seeds can lead to different plays once a menu changes. Smart and 250 manual games completed without errors, including 73 history replays. These samples measure prompts, not player wait time.
- **Off-site bluffs** · Smart skipped 5,239 possible access windows with a facedown root elsewhere and none on the attacked server. Opening every such window would have added 4.37 prompts per game on those same paths. At the HQ jack-out decision, Pause next and Always with a remote Offworld Office reproduced the Runner view and Undo state of an automatic Magistrate Revontulet pause. A public HQ upgrade pause remained reversible.
- **Table** · Both La Costa Grid and Ubiquitous Vig orders, target selection, Collect, Pick one and Hide passed all 66 [responsive layouts](#responsive-ui-checks) using a muted, locally bundled table with in-memory matches. Covered short landscape phones, all iPhone Duo layouts, 48 touch rotations, desktop pointer and keyboard, Chromium safe areas and both fold directions. Chromium and WebKit were emulated. Physical devices and a live multiplayer connection were outside this walkthrough. Hearts and Minds and Cohort Guidance Program were checked in the engine.
- **Automated checks** · All 1,888 tests, TypeScript, 473 campaign clips and the production build passed.

## Puzzle library, Daily three and animated solutions · December 4, 2026

- **Library** · Passed all 66 [responsive layouts](#responsive-ui-checks) in muted Chromium and WebKit, including all ten iPhone Duo windows, short landscape phones, both hinge directions, zero-width folds and safe areas. Checked side, difficulty, goal and progress together, card and title searches, empty results, Clear filters, Surprise me, reopening a filtered board, Back, Forward, reload, guest expiry text and What’s new. Used touch on phones and tablets, pointer and keyboard on desktop.
- **Daily three** · All 66 layouts passed. Reopened a previous solve, restarted, solved again, stepped back, followed both Next daily puzzle actions, finished the trio, reloaded and crossed midnight UTC. Checked the opening puzzle through board controls and the other two through a second connection to the same account. Moved the entrance effect onto the title so the button stays tappable throughout. Checked all 44 titles across 23 daily selections per layout.
- **Playing** · All 66 layouts passed a missed goal, Restart, Step back, a real Paid Overtime win, personal move review, reopening the solve, undoing and scoring again, filtered Next puzzle and return to the library. Checked normal and reduced motion, result controls and all 48 ordinary touch rotations. At 320×568 the existing double-tap guard ignored an immediate tap near the library tap. Repeated play passed with a half-second pause.
- **Solutions** · In all 66 layouts, inspected a card, revealed both hints, kept a hint across rotation and a solution step across dismissal, revealed the whole line, played, paused, changed speed, stepped, jumped to the end and returned to the live board. Checked focus, guest access and signed-in links. Separately watched all 44 demonstrations play all 558 moves at 4× across Chromium and WebKit. Every line finished with animation and returned to an unchanged board without credit.
- **Interrupted requests** · Opened a fresh signed-in table link, reloaded, simulated a failed demonstration, dismissed a delayed retry and delivered the late reply. All 66 layouts passed including restored focus, retained hints and unchanged solve totals. Scrolling the error into view fixed 17 layouts where it initially appeared below the dialog.
- **Rules and scope** · All 1,850 tests, TypeScript, 473 campaign clips and the production build passed with the puzzle changes isolated from concurrent timing work. Verified the original puzzle recovery checks, trash targets and exclusions, access control, persistent credit and the solving seat’s view of every winning line. The checkout build also passed after an interim Runner lesson failure during the timing edits. Restarted this checkout on port 4310 and matched the served HTML, bundles, manifest, socket version and release notes. Browser coverage used emulation. Physical devices were not tested.

## In-game controls and resizable chat · December 4, 2026

- **Player controls** · Passed all 66 [responsive layouts](#responsive-ui-checks) in Chromium and WebKit, including the ten iPhone Duo windows, short landscape phones, hinges and safe areas. Checked Pause next, Timing, Hint, Match, Menu, shortcut labels, editing and disabling keys, the Field guide and What’s new. Repeated with guest and lesson controls. Corrected a tooltip under the notch, crowded keys on the stacked fold and a clipped pause label at 1024×768. Focused retests passed in both engines.
- **Taking back moves** · All 66 layouts passed for single-player and multiplayer. Checked immediate Undo, opening Rewind from either state, votes, stale history, connection loss, keyboard focus during a delayed response, postgame recovery, Heist restrictions and puzzle controls. The selected decision survived 48 touch rotations.
- **Chat and log** · Checked players and spectators in all 66 layouts. On all ten desktop browser and size combinations, dragged the divider, collapsed and restored both lists, reset the split, used the keyboard, opened full history, sent messages and kept drafts through resizes. Checked unread previews and scrolling, including long messages, and verified the saved split on reload. Decision controls stayed in place through transitions with motion on and off. Also checked all three full-info perspectives and the single-list fallback when space is tight.
- **Card selection** · Choosing a card could leave an empty area where the log had been. Kept the log and divider in the desktop panel. Rechecked selection, collapsing, restoring and resetting with chat open and closed on all ten desktop cases.
- **Default visibility** · All ten desktop cases opened chat without taking keyboard focus. Closing and reopening persisted across reloads. Drafts and the visibility choice survived Undo, history, rewind requests and votes. Narrowing an untouched desktop panel never opened a dialog. Repeated the motion checks, four limited-height cases and 17 full-info spectator checks with the new default.
- **Layout between games** · Passed all 66 layouts with two separate matches as both a player and a spectator. Checked the actual panel heights after a drag, keyboard resize, collapse of either list, reload, restoration and reset on desktop. A new tab restored the split. The same account in an isolated browser profile kept the default. A temporary height limit and a click without dragging left the saved split alone. No draft carried into the next game. On compact layouts, chat stayed closed on entry.
- **Build and scope** · TypeScript, 473 campaign clips and the production build passed. One guest-account test hit a socket write error. It passed in isolation and the full rerun passed all 1,817 tests. Restarted port 4310, verified the served assets, socket version, release notes and test login, and tried the controls in a populated local room. Tests used browser emulation. Chromium used touch holds and WebKit used focus or simulated holds. Physical devices, software keyboards, report submission and production were not exercised.

## Room access, live spectators and desktop chat · December 4, 2026

- **Room settings** · Passed all 66 [responsive layouts](#responsive-ui-checks) in muted Chromium and WebKit, including all ten iPhone Duo windows, short landscape phones, both hinge directions and safe areas. Checked hover, keyboard focus, Escape and taps on room info. Compared settings in the directory, waiting room and game. Tested private seats with public viewing, full info by link and from the lobby, both players’ consent, shared and players-only chat, and What’s new.
- **Tooltip retests** · A 320×568 WebKit pilot missed a tap. The tooltip now ignores scroll events that leave the room in place. A separate 594×406 Chromium stress run timed out closing it once. Repeated opening and closing on alternating rooms 15 times each at 320×568, 594×368 and 594×406 in both engines, then repeated the tooltip walkthrough on all 66 layouts. Both reruns passed.
- **Watching** · Checked the automatic transition from waiting to playing, all three full-info perspectives, public links with hidden cards, Back, Forward, reload, leaving, revocation and rematches. Interrupted a pending subscription in each engine. Leaving before reconnect kept the spectator out, while staying at the table restored one subscription.
- **Player controls** · All 66 layouts passed with both public and full-info viewers. Verified a single live count beside the title or inside Menu, the player-only roster, link copying, canceling and confirming revocation, and closing viewing after a game. Old links stopped working. Repeated all 66 after correcting a close-button focus ring that touched a settings label on 568×320 WebKit.
- **Chat and motion** · All 66 layouts passed with normal and reduced motion. Checked arrivals and departures, message previews, unread badges, Reply, sending, Escape, match log, rewind, history and results. Played with chat docked on desktop and checked drafts through 48 touch rotations. Sampled the positions of the decision controls during spectator arrivals and departures. The buttons stayed in place and chat did not steal focus.
- **Privacy and presence** · Server tests covered per-account counts across tabs and replicas, private names, chat permissions, consent, hidden information, revocation and replay isolation. Also checked late listeners and cleanup after a server exit.
- **Build and scope** · Passed all 1,817 tests, TypeScript, 473 campaign clips and the production build. Restarted port 4310, matched the served HTML, manifest, JavaScript, CSS, socket version and release notes to the build, and signed in to open room setup. Responsive checks used emulated devices, disposable game servers and simulated clipboard writes. Physical devices, software keyboards and production were not tested.

## Multiplayer directory, spectators and shared chat · December 4, 2026

- **Directory and rooms** · Passed all 66 [responsive layouts](#responsive-ui-checks) in muted Chromium and WebKit, including the ten iPhone Duo windows, short landscape phones, both fold directions and safe areas. Tested empty results, all three filters, a locked room, a long name, invalid codes, opening an invite, returning to a seat and the sign-in prompt. Chose and changed Standard decks, switched sides and verified preset and chosen identities in the room and on another account’s listing. Checked animation events, reduced motion, touch rotation with setup open and desktop keyboard activation.
- **Viewing** · The same walkthrough covered private watch links, mandatory public-card viewing in public games, opting out of chat during play, full-info consent, copying and revoking links, switching perspectives, Flip, Back, Forward, reload, leaving a game and removing finished tables from the directory. Checked What’s new on a guest page.
- **Invite-only seats with public spectators** · Passed all 66 layouts. Checked invitations, switching sides, both identity portraits, joins, ready and cancel, watching without a seat, the automatic transition into play, re-entry from the directory and closing viewing. Players and viewers exchanged messages before the second seat filled and after the deal.
- **Table chat** · Passed 66 layouts, including 48 touch rotations. Players and spectators saw the same transcript with one copy of each send. Verified sender roles and audience, previews over the board, Reply, dismissal, unread markers, long messages, validation recovery, draft retention across perspective changes and acting while a preview was visible. With chat off, both public and full-info viewers lost access while players could still send. Accepted and declined rewinds each passed eight additional checks that also covered closing viewing with an unsent draft.
- **Unread messages** · Joining the second seat used to reset the host’s read position and draft. A shared conversation now keeps its ID through the first join. All 11 focused retests passed in Chromium and WebKit, including a short landscape phone, both hinges and a safe area. Leaving, changing sides and starting a rematch still clear the conversation.
- **Privacy** · Server tests covered private directory IDs, deck changes, hidden cards, decisions, draw order, logs, distinct public and full-info perspectives, revocation and chat delivery across replicas. Checked stale sends, chat limits, rematches, recording expiry and the absence of chat from replays.
- **Build and scope** · TypeScript, 473 campaign clips, the production build and all 1,813 tests passed. Restarted the local server on 4310 and verified the served HTML, manifest, JavaScript, CSS, socket version and What’s new. Browser checks used emulation and disposable accounts. Physical devices and production were not tested.

## Frame delivery and game performance · December 3, 2026

### Home

Replayed the [same 18 clicks](#diagonal-home-wipe-and-frame-delivery--december-3-2026) on the same local server with the captured production files, the previous local build and the updated one. Enabled normal browser caching after substituting the bundles and gave tracing 400 ms to start. Recorded Chrome's frame events without running a JavaScript stopwatch on each refresh. The comparison here uses no CPU slowdown and no competing test browsers.

[Chrome's frame guide](https://developer.chrome.com/docs/devtools/performance/reference#frames) describes a partial frame as one where only some visual updates were ready. The compositor can keep translating the window while a newly drawn part of the scene falls behind. For the counts below, match each `DroppedFrame` marker to the reported frame sequence, as in the earlier test. A single sequence can have both a partial and a complete pipeline report. Adding up all raw pipeline reports would double count frames.

| Same route, 120 Hz | Partial markers | Full misses | Raster tasks | Gaps over 21 ms during seven wipes |
| --- | ---: | ---: | ---: | ---: |
| Public build `19cdfcb` | 12 | 0 | 12,971 | 0 of 305 |
| Previous local build `e19d4a9` | 19 | 0 | 2,143 | 3 of 261 |
| Updated, first pass | 36 | 0 | 2,130 | 3 of 258 |
| Updated, second pass | 24 | 0 | 2,132 | 1 of 273 |

Count intervals between distinct presentation timestamps on Chrome's presented frame reports within each of the seven individually selected wipes. The median was 8.3 ms throughout. The longest interval was 16.7 ms in production and 25 ms locally. The newer cut lasts 360 ms instead of 410 ms, so the sample sizes differ. This measures Chrome's reported presentation cadence, not the monitor's pixels or how visible a particular delay was.

Adding only the continuous `requestAnimationFrame` sampler moved production from 12 to 14 partial markers and the previous local build from 19 to 46. The latter run had **fewer** long intervals inside the seven wipes (one). A callback can make the main thread a participant on frames that otherwise need only compositor work. The earlier callback p99 measures JavaScript delivery. It cannot tell whether every part of the picture moved together.

The incoming painting also briefly lost visibility behind its own moving clip. Four times in the previous local trace the scene began playing, paused and started again. Observing the fixed backdrop eliminated those restarts. Reusing the painted React subtree avoids rebuilding the same illustration at each wipe boundary. Neither change consistently lowered the partial count.

During the seven spaced selections on the two updated runs, 30 of 34 partial markers landed before the wipe or in its first 85 ms. Nine on each run came from leaving Welcome. Zero of the flagged Home sequences on either run carried a missing-tile flag. Production started moving the preview immediately and added character layers after the cut. The current build assembles the moving art first. The first reveal started 74–75 ms after clicking versus 23 ms in production. Later local starts took 25–66 ms. These are animation events, not input-to-screen measurements.

In a separate seven-selection check, removing only the loading guard started the wipe immediately and raised partial markers from 17 to 30 and 31. It could also reveal the preview before the painting was ready. Kept the guard. Predecoding the Home illustrations in a diagnostic run still left a 64 ms first start. The traces do not establish which internal browser operation accounts for all of the first switch delay.

Freezing just the Welcome train before the first click changed eight markers to seven in each of two paired trials. The longest in-wipe gap stayed at 25 ms and the first wipe still started after 75–76 ms. Kept the moving train. The initial delay was also present with the profiler off and with keyboard input.

### Beyond Home

- **Live board** · Two muted 96-second Chromium games at 390×844 with 3× pixel density and 4× CPU slowdown. Replayed the same Hard Anarch vs Hard Jinteki game (`power-2`, Steady, full motion), changing only the click-spend animation. Both finished 8–2 for the Runner with the same 89 revisions, 48 taps and five peer moves. Fading a tint over the white diamond kept the glow and reduced paint records from 19,552 to 17,326 and raster tasks from 25,053 to 23,880. Chrome marked 769 then 606 partial updates, plus 19 events without the partial flag in each run. The p95 time from input to the second animation callback was essentially unchanged at 121 and 120 ms. One pair of traces can establish the repaint cost more confidently than a change in perceived speed.
- **Replay** · Loaded the recorded game at step 8, played to 11, paused, then stepped back. The isolated table and replay controls had zero paints, raster tasks, layouts, timer firings or animation callbacks during the settled intervals (1.65, 2.1 and 2.1 seconds). This excludes the surrounding menu and ambient scene. Checked both sides' clicks, multi-click payments, gains, an interrupted effect, reduced motion, replay controls and desktop arrow keys across all 66 layouts.
- **Deck Workshop** · Two paired Chromium runs at 1440×900 with all 259 Runner cards displayed. Alternately added and removed a card 14 times. Previously this rendered 3,843 rows. With stable edit handlers and each row receiving only its own quantity and deck rules, it rendered 21. Median scripting fell from 4.1–4.3 to 1.2 ms per edit. Typing the first search letter after expanding the catalog took 42–43 ms through layout before and 14 ms after. These timings exclude presentation. Opening card details still cost about 45 ms through layout.
- **Heist and Campaign** · Compared 820 ms intervals of steady motion in isolated scenes at 1440×813, 2× display scale, Chrome 149 on Metal. At Safehouse dawn, moving the clouds inside fixed masks took raster tasks from 2,853 to 297 and full misses from 50 to zero. At dusk they went from 3,004 to 603 and 33 to zero. Across 23 sampled scenes there were no full misses after the changes. Seven Campaign paintings previously triggered layout 98–99 times per sample. Moving the illustrated cutouts on separate layers brought layout, paint and raster work to zero in those seven samples. The Relay still used about 62 raster tasks per draw. The short animated routes on the city and raid maps took 4–10 ms of aggregate raster time per sample with no misses. Kept those paths.
- **Long sessions** · On all 66 layouts, opened three Runner puzzles, returned to the first and reloaded it. Tested 21 guests and 45 signed-in sessions. For each signed-in player, also delivered two unrelated games to the same tab with a hint dialog open. The active table and dialog stayed mounted. Only the current seat and the latest incoming board need full snapshots in memory. Earlier matches use the existing watch request when reopened.
- **Whole screens** · Sampled each signed-in route at 1440×900 for 1.25 seconds after it settled. History, Multiplayer, Puzzles, Workshop, Skirmish and the Campaign opener needed no further layout, paint, raster, animation callbacks or timers. Composited rain and other ambient motion still drew frames. The first Heist and Safehouse screens spent 10.79 and 3.45 ms total in layout. The boat wake reads its vessel's current position about 30 times a second. Those reads accounted for 3.95 and 1.24 ms respectively. Deferring them added lag without reducing layout time, so the spray still follows the moving hull.

### Responsive coverage for this pass

The built Home screen passed all 66 layouts with 45 guest and 21 signed-in sessions. Checked both directions, rapid input, keyboard focus, touch and rotation, opening Puzzles and returning, and switching to reduced motion mid-wipe. Across 19,491 animation-frame samples and 641 completed reveals, no incoming scene restarted, lost its underlay, showed early, replaced its moving art at completion or caused page overflow. Separately delayed and failed a puzzle image in both engines, changed selection, retried and verified still art.

Used the [66 emulated layouts](#responsive-ui-checks) in muted Chromium and WebKit for the board, deck editor and art checks. This includes all iPhone Duo sizes, short landscape phones, both fold directions and safe-area overrides. The Workshop checks included adding and removing cards, list and gallery views, pagination, search, filtering, inspector edits, copy limits, Gateway restrictions, keyboard focus and rotation. The art checks mounted 38 real compositions across Home, Campaign, Heist districts and jobs, including modal pause and resume on 13 and still artwork. Rechecked the trolleybus and earring on all layouts after fixing a missing WebKit cutout. These checks cannot establish battery drain, physical display behavior or frame pacing on real phones.

## Diagonal Home wipe and frame delivery · December 3, 2026

The public JavaScript and CSS from `netrunner.penguintoast.net` matched a local rebuild of `19cdfcb` byte for byte. Replayed those files and historical builds locally, with the same assets, server, cold browser context and audio setup. The production site only served public files for comparison.

**Regression** · The slanted wipe and its layer management were unchanged between production and `01e4095`. The increase started in `9ff4d4c`. It moved the rain animation inside SVG groups and added storm skies and a puzzle mechanism with moving parts in a painting-sized SVG. Chrome couldn't accelerate many of those transforms at 2× display scale. Large areas needed fresh pixels even after the wipe ended. During transitions up to three scenes could run together.

**Replay** · Chrome for Testing 149 on an M3 Max with Metal, 1440×813, 100% zoom, 2× browser display scale. Use `--force-device-scale-factor=2` at browser launch. Setting only the viewport pixel ratio can miss the regression. Unlock muted audio before recording. Select Skirmish, Multiplayer, Heist, Campaign, Puzzles, Skirmish and Puzzles at 860 ms intervals. Then select Heist, Multiplayer, Skirmish, Campaign, Puzzles, Multiplayer and Skirmish about 86 ms apart. Open Skirmish and Campaign, using browser Back after each. Compare the same 18 clicks in a fresh context per run.

| Browser build | p99 frame interval (ms) | Raster tasks | Frames missing tiles | Partial updates | Fully missed |
| --- | ---: | ---: | ---: | ---: | ---: |
| Production `19cdfcb`, two runs | 9.3 / 9.3 | 12,833 / 12,850 | 6 / 4 | 16 / 16 | 0 / 0 |
| Menus `4527a1d` | 9.3 | 13,438 | 8 | 13 | 0 |
| Layered city `9ff4d4c`, two runs | 32.4 / 25.1 | 25,429 / 26,278 | 61 / 81 | 110 / 118 | 92 / 58 |
| Last affected build `01e4095` | 9.4 | 23,881 | 85 | 104 | 0 |
| Same build, fade in place of animated clip | 16.6 | 20,180 | 34 | 80 | 0 |
| Same build, art from `9460908`, unchanged wipe | 9.4 | 9,473 | 35 | 67 | 0 |
| Fixed diagonal window `29c0e663dfd3`, two runs | 9.4 / 9.4 | 2,147 / 2,145 | 6 / 10 | 73 / 72 | 0 / 0 |

- **Interpretation** · Intervals use animation frame callbacks. Missing tiles count distinct frame sequences flagged for pending raster or recording in Chrome’s `PipelineReporter`. Classify a `DroppedFrame` as partial when it has a partial update or Chrome also presented that sequence. The latest build still has more partial updates than production. Neither these counters nor a single good p99 measure the number of visible flashes.
- **Controls** · Count raster tasks 500–810 ms after a selection, once the cut has finished. On `01e4095`, changing only the weather layers reduced Heist from 572 to 175 and Campaign from 880 to 278. Replacing only the puzzle mechanism reduced Puzzles from 556 to one on both visits. In the final build the same windows logged zero, two and zero tasks. A separate rapid-switch test reproduced an older snap on production too. A third selection promoted a partly revealed layer to first child, immediately dropping its clip. The current two-layer transition keeps the visible cut intact and takes the latest selection next.
- **Compositing** · In a separate 20-input experiment, skewing and unskewing whole paintings produced 135 frames with missing tiles. A straight window had eight and a fixed polygon had nine. The final wipe translates a fixed slanted window and moves the artwork back by the same distance. Chrome reported zero failed animation composites on both final runs. The monorail glint shares the train canvas and other Home lights crossfade fixed segments. A separate idle trace recorded no paint or raster tasks in the settled samples of the six Home scenes. The compositor and train canvas still run.
- **Responsive walkthroughs** · All 66 [layouts](#responsive-ui-checks) passed in muted Chromium and WebKit, including ten iPhone Duo sizes, both fold directions, safe areas and short landscape phones. Checked both wipe directions, rapid taps and clicks, keyboard selection and focus, rotation, Puzzles and Back, and reduced motion during a cut. Used 45 guest and 21 signed-in sessions. Across 19,645 frame samples and 639 completed reveals, the previous scene stayed underneath until the next one was ready. No replacement at the end, extra layers or horizontal overflow. Separately delayed and failed a puzzle asset, switched away, retried and checked still art in both browsers.
- **Artwork** · In each layout, checked alignment and animation in four Home and five Heist scenes, pause and resume in three, and still images in all nine. Checked rendered light trails at both ends in Chromium and WebKit. In a second pass across all layouts, all 396 identity portraits entered once after load. Changed and inspected decks and identities in both Skirmish seats and Deck workshop.
- **Capture limits** · Tracked temporary markers in rendered video. Chromium at 1440×900 and WebKit at 382×580 stayed within one pixel. Two of 149 measurable WebKit frames at 1440×900 shifted by 10 and 2 pixels. Separate WebKit screenshots also showed occasional offsets even when animation-frame geometry was stationary. Physical displays and the player's own tab were not measured. No browser-specific fallback added. TypeScript, 473 voice clips, production build and 208 UI and database initialization tests passed.

## Multiplayer room names · December 3, 2026

- **Create room** · All 66 [responsive layouts](#responsive-ui-checks) passed in muted Chromium and WebKit, including the ten iPhone Duo sizes, short landscape phones, folds and safe areas. Checked the default name, blank input, trimming, Unicode, the 64-character limit, correcting a rejected control character, switching formats, canceling and reopening. Used touch, desktop clicks, Enter, Escape, focus return and rotation with a draft.
- **Joining and watching** · Created public and invite-only rooms with disposable accounts. Checked the sign-in prompt, private listing visibility, invite links, both seats, Back, Forward, reload, Ready, Resume, Watch live, history search and What’s new. A long room name crossed the hinge in the stacked lobby. The room list now scrolls in the lower pane. A guest page timed out during a concurrent rebuild. The full run passed on isolated build `1448072a96ec`.
- **Room settings** · Repeated all 66 layouts on the checkout build. The name survived side changes, both access settings and all three spectator choices. Opened a full-info room, checked the warning, switched sides and closed it.
- **Persistence** · Server checks covered automatic and custom names after a player leaves, seat replacements, same-side and swapped rematches and three cold restarts. TypeScript, 473 voice clips, the production build and all 1,804 tests passed. Physical devices and production were not tested.

## Home artwork wipe · December 3, 2026

- **Navigation** · Passed all 66 [responsive layouts](#responsive-ui-checks) in muted Chromium and WebKit with 45 guest and 21 signed-in sessions. Switched through all five modes in both directions, changed selections on consecutive frames, rotated touch layouts, used keyboard controls on desktop, opened All puzzles, returned with Back and enabled reduced motion mid-wipe. Covered short landscape, the ten iPhone Duo sizes, hinges and safe areas.
- **Continuity** · Across 21,095 sampled frames there were at most two scenes, no horizontal overflow and no visible incoming scene with unfinished artwork. All 634 completed wipes kept the same moving layers through the handoff. Eight WebKit layouts initially reported a transient position difference. All passed on recheck with synchronized animation clocks and two immediate repeat measurements. In a separate WebKit pixel check at 382×580 and 1440×900, the markers on the painting stayed within one pixel in 1,080 captures during wipes.
- **Loading** · At 960×540 in both browsers, delayed the Puzzles workbench, selected a different mode while it was pending and verified the old scene kept moving. Blocked the workbench on a fresh load, checked the still fallback, then restored the file and verified playback. Checked both directions with the incoming motion visible mid-wipe and the same layers still in place afterward. Also switched modes with animated art off.
- **Performance** · Compared the crossfade in `9460908` with the wipe twice each using the 20-input Chrome 149 route below. Repeated one recording interrupted by a local server restart. At 100% zoom and 2× display scale, both versions had 9.3 ms p99 animation-frame intervals and one gap over 33.5 ms apiece. Neither reported transform or clip-path compositing failures. The wipe cost more paint work (4,107 vs 3,222 paint events), with fewer raster tasks (3,954 vs 4,040).
- **Frame delivery** · Chrome flagged 149 dropped or partial updates across 2,778 frame starts with the wipe, versus 97 across 2,784 with the fade. For the wipe, 107 were marked partial directly. The other 42 frame sequences also recorded a partially presented frame in the rendering pipeline. Small animated SVG strokes still run on the main thread. Tested locally, without physical phones or the player's browser profile.

## Home scene transitions · December 3, 2026

- **Navigation** · All 66 [responsive layouts](#responsive-ui-checks) passed in muted Chromium and WebKit, including all ten iPhone Duo sizes, short landscape, folds and safe areas. Used 45 guest and 21 signed-in sessions. Switched through all five modes with clicks or taps, interrupted the fade on consecutive frames, rotated touch layouts, selected by keyboard on desktop, opened the puzzle library, returned with Back and enabled reduced motion mid-transition.
- **Continuity** · Sampled 18,001 frames across those layouts. During the 11,325 transition frames, a fully opaque painting stayed underneath, with at most two paintings and one paused animation tree. No moving background bounds, horizontal overflow or incorrect final selections.
- **Artwork** · At each size, separately loaded all six Home scenes, 14 campaign scenes, seven district views and 11 sites in motion and as stills. Checked alignment and playback, including pause and resume behind dialogs. Compared rendered frames in both engines, restored the puzzle’s tabletop reflection in WebKit, then rechecked the turning key and rapid mode changes in all 66 layouts.
- **Chrome comparison** · Compared `01e4095` and the updated bundle twice each in alternating order, with browser audio unlocked before measuring. Used Chrome for Testing 149, Metal on an M3 Max, a 1440×813 viewport, 100% page zoom and 2× browser display scale. Each run used 20 inputs including rapid mode changes, Skirmish, Campaign and Back. Changing only the emulated viewport’s pixel ratio missed the issue.
- **Frame delivery** · Across both runs per build, Chrome recorded 1,082 → 0 transform acceleration failures and 30 → 0 clip-path failures. Fully dropped frames fell from 307 to 9 and partial updates from 237 to 108. Animation-frame intervals over 33.5 ms fell from 20 to one, an 83 ms gap on the first visit to Puzzles in one run. Some small light paths still animate their stroke on the main thread.
- **Coverage** · Physical phones, the player’s own tab and production were not tested. Separately, creating the first AudioContext in a cold test browser could stall the first mouse press for hundreds of milliseconds. It took 2 ms on a subsequent load in the same browser. No change to sound activation.

## A city in motion · December 3, 2026

- **Paintings** · Rendered six home scenes, 14 campaign scenes, seven district views and 11 Heist sites separately in each of the [66 emulated layouts](#responsive-ui-checks). All 2,508 combinations loaded, covered the frame, kept the motion aligned with the painting and advanced their clocks. Each returned to the original painting for system reduced motion. Checked dialog pause and resume on nine scenes per layout.
- **Home and puzzles** · On the same matrix in the built game, switched modes slowly and rapidly, checked the puzzle mechanism, opened All puzzles, selected Expert and used Back and Forward. Across 8,377 frames the page stayed within one pixel of the viewport, with at most three overlapping scenes, settling to one. Checked Settings, both motion controls, system preferences, touch rotation, keyboard activation and focus return. The narrow title entrance stayed in bounds across a further 696 frames.
- **Campaign and Heist** · Advanced and replayed dialogue, opened the journal and cast, visited the signed-in Safehouse and contacts, planned the first raid and opened Warehouse details and the Heist guide. Covered scenes paused, then resumed. Two Chromium waits at 385×609 and 932×430 timed out under load and passed on retry. Checked the release dialog over Puzzles at 382×580, 568×320 and 1440×900 in both browsers.
- **Puzzle fit** · On isolated build `9b39a7010046`, sampled eight phases on all 66 layouts. Three corners stayed within 0.05 source pixels of the socket at 25%, 50% and 72% of the cycle. Checked impact, release, pickup, Settings, touch rotation, reduced motion, keyboard focus, Expert and browser Back. Inspected the snap again in both browsers with the concurrent rendering changes. Verified the seated fit on the local game server at 1024×768.
- **Sky and rail** · Sampled nine phases of each of 12 cloud and rail sequences in both engines. Separate cloud paintings removed a moving tower fragment in the evening Safehouse and kept painted rain from sliding across the storm scenes. Rechecked the cloud masks over the skyline, awning, lightning, cranes and window frame. After replacing the four skies, tested alignment, pause, resume and reduced motion in all eight scenes sharing those masks across all 66 layouts.
- **In-game recheck** · Repeated the walkthrough with the new skies. All 66 layouts passed, 18 on build `fb8e24991e6d` and 48 on `27a0a9ead76f` with concurrent menu changes. Three layouts crossed the rebuild between guest and signed-in sessions and 11 timed out under load. All 14 passed individually with the original time limits.
- **Art and fallbacks** · Inspected the viaduct bends, bridge occlusion, observation lift, cloud joins, wakes, trolleybus, earring and the key, fingers, sliding plates and reflection through the puzzle cycle. In both browsers at 844×390, blocked each of the 11 new images separately. The original painting remained visible and reopening the scene after restoring the file brought motion back. Reduced motion skipped the extra files. Moving the scene offscreen paused it.
- **Coverage** · Muted Chromium and WebKit, including all ten iPhone Duo sizes, short landscape phones, Chromium folds and safe areas. Physical devices and full campaign and raid playthroughs remain untested. TypeScript, 473 voice clips and the production build passed. One account test timed out under load, passed in isolation and passed again on the full 1,804-test rerun with three workers. Verified the local server’s scripts, styles and all 64 scene assets against the build.

## Menu transitions and room controls · December 3, 2026

- **Home** · In muted Chromium and WebKit, opened each mode, went from the Safehouse to planning and back, visited the workshop and history, and used browser Back and Forward. The selected mode survived every return across all [66 layouts](#responsive-ui-checks). Rotated ordinary touch layouts with Settings open. Repeated the Skirmish and Settings path with reduced motion. No horizontal overflow in 966 additional frames across seven narrow WebKit sizes.
- **Selections** · On the same matrix, switched sides, factions, deck sets, difficulty, puzzles and chapters. Switched workshop panes and card types, filtered match history and returned from replay. All 1,787 sampled selection indicators lined up with the chosen control. Guide, nested card details, Learn to play, Settings, reporting and release notes opened without moving the close target.
- **History** · Held requests open at 1366×768, 390×844 and 568×320 in both engines. Rapid typing sent one search. The loading indicator waited for a slow reply, and changing status, clearing or leaving the page discarded stale responses.
- **Multiplayer** · Changed sides, chose decks and toggled Ready in private rooms across the matrix. Rechecked the built CSS at 320×568, 568×320 and all four fold configurations with spectators off, public board viewing and full information. Across these 18 cases the Ready button and deck moved 0 px on Ready and Cancel. No control intersected a hinge.
- **Checks** · Used disposable accounts and guest games. TypeScript, 473 campaign clips, the production build and 17 PostgreSQL tests for history, multiplayer, guest retention and releases passed. Device sizes, touch, safe areas and folds were emulated. Physical devices remain untested.

## Unlock for Corp ice · December 3, 2026

- **Rezzing** · On all [66 emulated layouts](#responsive-ui-checks), rezzed Palisade and resolved its subroutine with normal and reduced motion. The Corp saw the stripes open from the center and the Runner saw the sleeve flip. Both seats kept the strength shield, halo and subroutine highlights. With reduced motion the final card and shield appeared immediately. Checked Nico Campaign’s nine credits and Manegarm Skunkworks from both seats.
- **Input** · Used muted Chromium and WebKit with engine projections, including all ten iPhone Duo sizes, short landscape phones, folds and safe areas. Taps, clicks, Enter and Space reached the expected actions. Rotated the 48 ordinary touch layouts with the rez pending. No physical devices were tested.
- **Replay** · Imported Corp, Runner and both-sides replays in the built game at 1440×900, 382×580 and 568×320 in both browsers. Checked flipping perspectives, automatic passes, advancement counters on stacked ice, installing rezzed ice, simultaneous changes, stepping back mid-rez and seeking. WebKit sometimes left cancelled overlays in place. After the cleanup fix the 568×320 stress case passed five consecutive times.
- **Interruptions** · On all 66 layouts, rezzed and derezzed two stacked ice, an asset and an upgrade together. After four rapid reversals, finishing or cancelling the animations left both seats with the correct card faces and no stray overlays. Reduced motion skipped the effects. Live multiplayer transport was not tested.
- **Build** · TypeScript, 473 campaign clips and the production build passed. Three account tests timed out under load on the first run. They passed in isolation and all 1,804 tests passed on the full rerun.

## Heist choices and debrief motion · December 3, 2026

- **Runners and kits** · Across all [66 emulated layouts](#responsive-ui-checks), switched among all 12 Runners, 8 loot kits and 12 mastery kits, changed factions, inspected cards, checked locked and unlocked actions and rotated with a gallery open. The grids and controls stayed in place over 16,318 selection frames and 3,556 opening frames. In Chromium and WebKit at desktop, portrait and short landscape sizes, the right thumbnail remained visible in all 988 frames awaiting delayed gallery art.
- **Planning and raid loot** · Checked choosing a Runner and signature, changing the loot pick, choosing a lead and support, reopening a picker immediately and returning focus. Exercised both opening links with long names at every size. The 42 px jump at 1180×820 is gone. Checked normal motion, both ways of enabling reduced motion, and the stationary pulse on split displays.
- **Debrief** · Tried no loot, one choice and three choices, including rapid switches with and without a new contact. Checked wins, losses, recruitment, mastery, sideboard, security, loans, outposts and beacons. Scrolled to rewards and back. Checked one and three Overdrive prints, opening a card during the reveal, keeping Classic and equipping the new art. The three prints started 90 ms apart. The inspector controls held still.
- **Timing** · With normal asset caching, 36 choices at 1366×768, 390×844 and 568×320 in both engines produced 30 flights and six short pulses. All landed on stationary controls and cleared. Checked cold art, the updated portrait crop and interruption on a further 3,953 debrief frames at 951×585 and both phone sizes. An unloaded face gave a pulse without a blank or late card.
- **Playthrough** · All 66 layouts passed guest and signed-in checks with disposable saves. Played three raids with the engine, changed gear, conceded the finale, inspected and kept Conduit, checked the Collection cue and opened Records. Verified the choice after reload and an early loss without loot. Separately tested ten projected debrief outcomes per layout. Five Chromium cases exceeded a five-second action timeout under load and passed on retry.
- **Coverage** · Muted Chromium and WebKit, including all ten iPhone Duo sizes, short landscape phones, folds and safe areas. Physical devices remain untested. TypeScript, 473 campaign clips, all 1,804 tests and the production build passed.

## Card handling and the Heist Safehouse · December 3, 2026

- **Hand and board** · Played both seats on all [66 emulated layouts](#responsive-ui-checks). Checked one, five and ten cards, paging either way, inspecting the outer cards, choosing a server, installing, rotating and discarding three of eight. Back and Escape returned to the source card, including keyboard selection with number and arrow keys. Checked 16 more rapid interruptions with motion enabled. At the lower edge of the fan, the first, middle and last cards in five- and ten-card hands kept their hover previews in both browsers.
- **Touch and motion** · Repeated the drag walkthrough with normal and reduced motion. Checked sideways browsing, diagonal plays, Conduit, a new remote, invalid drops, cancellation and interruption. On the 35 layouts where a drag scrolled the board, cancellation restored both axes. Played all 30 opening lesson decisions on every layout, then all nine lessons at 1440×900, 390×844 and 568×320 at both motion settings.
- **Runners and Collection** · Checked new, partial, active and fully unlocked states, switching factions, all 12 Runners, recruitment, mastery, card details, nested focus return, route and kit choices. Across 563 sampled animation frames the portraits stayed in place. All 792 Mastery selections kept the planning action in view. Verified the Runner and signature submitted, contact links, art previews, equipping one or all prints, restoring Classic, Guide sections and returning to the same scroll position.
- **Records** · Checked the empty grid and all 48 matchups, switching between Corp factions and divisions, identity details, plan tooltips and rotation. Verified that the header stayed in place using layout coordinates so the brief button press animation did not affect the measurement. Checked tooltip bounds against the dialog in both fold orientations and all safe areas.
- **Heist walkthrough** · On all 66 layouts, checked the built game with guests and signed-in accounts on disposable schemas. Followed Guide to Learn to play, used browser navigation, started the Warehouse, inspected active Records and cancelled abandonment. Played three raids with the engine, reviewed finale gear, conceded, kept Conduit, opened the last result from Records and checked the kit after reload. Also tried an early concession with no loot.
- **Coverage** · Used muted Chromium and WebKit with real game sessions and projected boards and collections. On 32 Chromium touch layouts, browser touch input covered 17 overflowing hands and 26 scrolling boards. WebKit coverage included taps and simulated drag paths. Physical devices and native Safari gesture arbitration remain unverified.
- **Build** · TypeScript, 473 campaign clips, all 1,804 tests and the production build passed.

## Width available to the opening hand · December 3, 2026

- **Opening lessons** · Checked all 30 player decisions on each of the [66 emulated layouts](#responsive-ui-checks). All three opening lessons fit every card without horizontal scrolling, arrows or fading. No clipped edges or overflow in the instructions.
- **Motion** · Sampled 13,982 frames across 32 animated walkthroughs from drawing Cleaver through breaking the ice. The arrows stayed hidden and the hand held its position after the install.
- **Desktop** · Checked the draw, install, run, break and continue sequence at 13 window sizes from 1081×651 to 5120×1440 in both Chromium and WebKit. The hand, player headers and lesson panel held their widths. At 1920×1080 the hand has 1,037px instead of 742px. At 3440×1440 it has 1,120px instead of 805px.
- **Landscape safe areas** · At 667×320 with 47px insets, the opening hand now gets 301px instead of 260px. Checked regular games on both seats at all three landscape inset sizes, including paging larger hands, selection, installs and discards. All 15 payment walkthroughs passed. These checks used muted browser emulation, without physical devices.
- **Build** · The production build, TypeScript, 473 campaign clips and all 1,804 tests passed.

## Hand layout and the first install · December 3, 2026

- **Guided play** · Followed the first three lessons on the real board with engine snapshots across the [66 emulated layouts](#responsive-ui-checks). Checked each guided input against its expected command, measured the outer cards and checked the hand against the lesson panel. Also ran all nine lessons at 1440×900, 390×844 and 568×320 with motion on and reduced.
- **Get past a barrier** · Sampled the hand, rig and server through the Cleaver install and the next run. Checked the break and continue steps at HQ and Archives on short screens. At 667×320 with safe areas, the six-card fan still needed scrolling in this pass. The width adjustment above resolved it. At 2560×1440 and 3440×1440 all six cards fit.
- **WebKit** · Watched through the end of the ice glow on Archives. On the split board, centering the server row keeps the hand and rig in place when the glow disappears.
- **Regular games** · Walked both seats through the same 66 layouts with one, five and ten cards and a three-card discard from eight. Checked individual card and inspect targets, selection, server targeting and rotation. Paged each overflowing hand both ways and checked keyboard focus, Enter and Space. Used muted Chromium and WebKit with projected states. Physical devices were not tested.
- **Build** · The production build, TypeScript, 473 campaign clips and all 1,804 tests passed.

## Heist planning and progression · December 3, 2026

- **Walkthrough** · Used the built game with muted guest and signed-in sessions on disposable PostgreSQL schemas. Entered the Warehouse, played through three raids with the engine, checked the finale equipment choices, conceded the finale, kept Conduit and verified it after reload. Separate paths covered an early concession with no loot and one with Swift as the only reward.
- **Planning** · Checked the first and active Safehouse, district contacts, records, the guide and Learn to play link, browser navigation, resume and cancelling abandonment. Generated route states covered all four districts, locks, skipped sites, nested previews and the veteran Runner switch.
- **Choices** · Checked independent lead and support picks, inspecting without selecting, a site kit versus a trial, sideboard presets, replacements, removal, cancellation and applying changes. Tested free installs with starter and fully unlocked kits, including same-type swaps and replacing either slot. The late-game fixture captured the selected Headquarters loadout before submission.
- **On the board** · Checked engine projections for ordered breaches, optional systems, raid wins and losses, lockdown, contracts and Jeitinho scoring. Verified the HQ guard appears only once after Archives and the remaining objective updates. Opened deck changes, inspected cards and checked the next action on the result screen.
- **Coverage** · Each walkthrough covered the [66 emulated layouts](#responsive-ui-checks) across Chromium and WebKit, including short landscape, Duo, hinges and safe areas. Used touch, desktop pointer and keyboard, rotation, focus return and dismissal. A Chromium close-button timeout at 669×902 and a WebKit profile request interrupted during navigation at 951×585 passed on repeat. Physical devices were not tested.
- **Build** · The production build, TypeScript, 473 campaign clips and all 1,804 tests passed.

## Migrating pre-digest saves · December 3, 2026

- **Reconstruction** · Checked the six oldest games against their original builds and cold-started the current engine at each of their 406 positions. This included the original chapter-one deal, a priority stop and a manual trigger order that Smart now skips.
- **Database** · Restored a private PostgreSQL backup, rehearsed the migration on a copy and migrated 1,294 local positions in 21 active games and 25 finished games with rewind. All 46 recovered. Thirteen pending prompts refreshed without undoing a move. No matches were blocked or busy. A second apply in rehearsal changed nothing. Ten closed Heist raids remained playback-only.
- **Playback** · Compared all 1,294 recorded frames and 75 exports across Corp, Runner and Both before and after conversion. They matched byte for byte. Disposable database tests covered divergent boards, stale keys, concurrent play, rollback, restart and forks across a migrated decision.
- **Build** · All 1,804 tests and 23 targeted Bun integration tests passed after combining the playable-save and archive converters. The combined converter also reproduced all 46 games from the restored backup. Checked TypeScript, 473 campaign clips and the production build with the committed UI isolated from concurrent edits. Verified the restarted local server’s HTTP assets, version, recovery schema and WebSocket handshake.

## Heist progression, city deals and mastery trials · December 3, 2026

- **Coverage** · Used the [responsive UI checks](#responsive-ui-checks) in emulated Chromium and WebKit. The 66 cases include all ten Duo sizes in each engine, short landscape phones and the eight Chromium fold and inset overrides. No physical phones or folding devices were available.
- **First two heists** · Played fresh guest careers through both debriefs. Checked the fixed Warehouse, recruiting Loup and Padma before trials appear, inspecting and keeping site loot, earning a mastery and site kit together, and returning to the Safehouse. The final spacing gave a double reward only one new sideboard bundle.
- **Sideboard** · Checked every milestone from 2 through 16 signatures across all 66 layouts. Opened locked dossiers, selected Runners, inspected signatures, switched presets, swapped and removed guests, canceled a swap, pinned a different guest and verified copy limits. A signed-in player’s guest card stayed pinned through Redraw 3 on both browsers at 594×368 and 1280×600.
- **City** · Walked the Safehouse, Loot, contact leads, Audit and planning interactions in each layout with a guest and a signed-in profile. Checked reloads, rotations and 264 additional district and viewport combinations with long labels, new-kit diamonds and contact badges. Fixed overlapping pins on short and stacked screens.
- **Trials** · Won real raids with a guest, inspected both offers and their supports, reloaded the pending decision, changed the pick and lead, applied the support kit, picked gear, entered Headquarters and banked the result. Checked the Audit name and trial-only concession, including canceling, rotating and finishing. Fixed a crowded result bar and WebKit keyboard focus. Each flow passed all 66 layouts. A lost prerequisite raid required another deal to reach the draft.
- **Systems** · Inspected the four new paintings and card forms, equipped and removed Overdrive and checked Afterimage’s live repeat-breach tracker, including rotation and dismissal. Both gallery and live tracker passed the matrix. See [system comparisons](bench/heist-systems.md) and [career and draft tests](bench/heist-progression.md) for balance results.
- **Recovery** · The previous build blocked five opening deals in a read-only check of 21 local games. All 61 active positions predated private digests. The five differed only in hand-limit source labels. All 21 resumed unchanged after the fix. Disposable database tests checked new digests after a restart and rewind, preservation of the old frame and rejection of a real board mismatch.
- **Build** · The production build, TypeScript, 473 campaign clips and 1,791 tests passed. Compared the locally served JavaScript and CSS byte for byte and verified the version, recovery schema 4 and Heist edition 23 over HTTP and WebSocket.

## Navigation and replay sharing · December 3, 2026

- **Navigation** · Opened all eight main destinations, reloaded deep links, used Back and Forward and returned to a filtered history page. Checked public rooms, private invitations, old invite formats, rotating the deck chooser and immediately returning from a reloaded workshop. Private spectator links require their own key on new tables.
- **Opponent access** · Played both seats through default sharing, a synced profile opt-out, one-way access, manual sharing, rematch and rewind decisions. Checked the private hands and deck order in downloaded JSON and gzip recordings.
- **Replay links** · Created links from history, results and playback, switched the start move and guest access, tested clipboard success and denial, replaced and revoked links, and checked signed-in and guest playback. Verified solo perspective choices, the read-only player and a direct sign-in at the requested move.
- **Coverage** · Used the [responsive UI checks](#responsive-ui-checks) with emulated Chromium and WebKit, disposable accounts and isolated PostgreSQL schemas. The clipboard tests simulated both outcomes. No physical iPhone Duo was used. TypeScript, the 473-clip voice check, the production build and all 1,777 tests passed.

## Historical save migration · December 3, 2026

The original release engines reproduced all 4,416 retained boards and private menus in 69 schema 2 games. Four games crossed a presentation update, so their earlier captions were checked with the preceding release. The schema 4 conversion preserved every recorded perspective. The current reader also reopened each of the 4,416 revisions as a rewind target and verified its private digest.

The cleanup removed 1,158 empty rewind positions and their matching decision rows after checking the encrypted backup, active ancestry, AI checkpoint references and bug reports. The retained revision numbers and parent links stayed intact.

## Route, Ratchet and board motion · December 3, 2026

- **Route** · Checked both Skyhook handoffs in live play, forward replay, a seek, reduced motion and immediate input. Also checked Warehouse, Sluice and the campaign’s HQ to Archives sequence. The visit labels keep their positions as checkmarks appear. A gone or ambiguous source leaves the new marker at its destination.
- **Ratchet** · Checked both seats, including Dr. Vientiane Keeling, T400 Memory Diamond, Superconducting Hub, Hypoxia and Running Hot. Marrow’s +3 and core damage’s −1 explain a single +2 change. Older recordings can lack the public source and still show the correct limit. Compact seats keep the count in place and shorten the temporary label.
- **Rendering** · Replayed 23 movement transitions, 24 event and operation transitions, and eight damage transitions in desktop Chromium and phone-sized WebKit. Checked early input, natural finishes, hidden hands and the fallback when the grip is offscreen. Measured the first five frames separately from full-match costs.
- **Layout** · In desktop Chromium, a ten-card discard went from 18 layout passes to 8 over the first five frames. Redrawing the Corp hand went from 15 to 10, the Runner hand from 16 to 11 and both hands together from 18 to 14.
- **Full match** · Repeated the same 89-step Hard Anarch vs. Hard Jinteki match (seed `power-2`) at 390 × 844, 3× pixel density and 4× CPU slowdown in Chromium with full motion. Both runs ended 8–2 for the Runner with identical decisions. Main-thread work fell from 30.94 s to 29.92 s and dropped frames from 705 to 621. Paint events rose from 19,937 to 20,308 and raster tasks from 24,746 to 25,117. This single pair of emulated runs gives no direct measure of battery life.
- **Checks** · Type checking, production build and all 1,765 tests passed. Browser walkthroughs resolved the choices at 1440 × 900, 390 × 844 and 568 × 320.

### Adding a board effect

Read public view changes and events before deciding what to show. Use [run motion](ui/table/runMotion.ts) to coordinate the run marker, outcome and alternate breach. Take measurements before adding overlays. [Card flights](ui/table/cardFlight.ts) share timing, landing geometry and transforms. [Effect trails](ui/table/effectTrail.ts) can start at a played card, a scoring agenda or an installed copy.

[Motion lifecycle](ui/table/motionLifecycle.ts) handles input, scrolling and cancellation. Use `afterBoardScroll` for a stable anchor and `prepareFlight` when CSS also needs to hide an incoming copy until launch. Return the stop function from `clearFlight` for temporary layers or `trackFlight` for special teardown. Pass the anchors whose scrolling would invalidate the path. A replay waits for `boardMotion`, while `boardFeedback` flashes can finish in parallel. Both stop on a seek or a switch to reduced motion.

## Mute and Bridge · December 3, 2026

- **Abilities** · Checked Direct Access from server selection through the final shuffle decision, Light the Fire! on a hidden root, and Klevetnik after its ice leaves play. Reinstalling the resource clears its old link. Hush keeps printed subroutines. Checked source details on hover and in the touch inspector.
- **Breach replacements** · Checked all nine cards from both seats. Beatriz and Eru leave success at the original server, including when a WAKE decision or a root choice precedes the first private access. Cataloguer takes over only on acceptance. A later standalone breach, a declined replacement and a redirect all keep their own presentation.
- **Playback and input** · Checked live, forward replay, seek and reduced motion with projected board positions in Chromium and WebKit. Live sizes included 320×568, 390×844, 568×320, 768×1024 and 1440×1000. Clicking Leave during the first signal advanced to the next R&D card immediately and cleared the old trail on desktop, portrait and landscape.
- **Build** · All 1,761 tests passed, along with TypeScript, 473 campaign clips, the production build and the three gameplay sequence layouts.

## From the first table to Pass · December 3, 2026

Reviewed the animation history back to the original game (`653cbc9`) through `8128035`. The references below locate the earlier designs. The browser runs focus on the interactions changed in this pass. They use both seats, simulated screen sizes and muted audio. This was a review by interaction, with representative cards played through each changed path.

| Earlier designs | What carries across the game |
| --- | --- |
| Damage, balances, status, speed and Last change (`a363979`, `3d91b72`, `768d364`, `b041d13`) | Tags and bad publicity use their respective symbols and a shared trail from an identified source. Nihilo Agent can change both at once. Luana Campos returns hosted publicity on leaving play. Separate counter and balance changes stay distinct. Shockline keeps the stage during damage while point changes light on the track. |
| Arc, scored cards, Circuit and rapid advances (`5dd62c0`, `20aa498`, `df583b9`, `fe72df5`) | Direct additions carry a public origin and their own value without firing a score or steal. Grouped awards share one arrival pulse per side. Delayed points and forfeits light the affected pips in order. Choices, results and very short mats use smaller presentations. Replays index gains and losses. |
| Scan, Deal, Spread, Fragment, played cards and Removed (`a83b0f2`, `0376405`, `b8b0896`, `86e1eca`, `232a245`) | Public Corp access notices and forward replay share Scan. Private R&D stays private. Chained operations land in a counted stack for each destination, including after damage. Played art stays inside the mat. Draws, Sever and other intervening effects still get their own beat. |
| Pulse, Signal, Slide, Build, Tracer, remote layouts and hosting (`cb87851`, `1ce452c`, `e88b392`, `623b8be`, `b2a0d95`, `5607553`) | Single ice and root relocations share Orbit’s visible slots without implying a swap. A move within one server keeps the short glide. A hosted strip can change rig size. Surviving cards keep their old position and size through that transition. Regrouping duplicates no longer flips them again. |
| Uplink, Trace, Cascade, MARK, Shift and identity feedback (`96de6ee`, `8787e93`, `623b8be`, `0394783`, `161307c`, `897b998`) | Public upgrades, assets and identities can explain a stop. The run marker stays at the attacked server during an encounter elsewhere. Nested subroutines name the contributing ice. Shared portrait and marker effects fire once. A change of target, a redirect, a bypass and a change of active player keep distinct cues. |
| Choices, trace bids, payment, prevention and order (`1633da3`, `7bd6c6e`, `085d24b`, `5278676`, `b791a2d`, `b8b3879`) | Retained the existing boundaries. A targeting preview is reversible. A trace, payment or prevention result requires a recorded outcome. A choice can interrupt a flight immediately. A persistent choice link can survive the animation. |
| Lessons, match boundaries, Spotlight and scenery (`9e22b16`, `3136996`, `5d6a369`, `410d3b1`, `933f6f0`, `97060d2`) | Opening lights use visible mission targets, including later jobs. Audit’s optional project and Evidence’s suggested targets stay neutral. Crosscut results use the shared painting layers and the played location. The chapter’s scripted blink stays in its dialogue scene. Lessons and puzzles retain their own entrances. |
| Replay, idle work and recent motion (`01510e0`, `f499e41`, `e50424c`, `8128035`) | Forward play uses live effects. A seek, rewind or perspective switch restores a position. Reduced motion keeps the recorded values. The pile, counter, click, strength and payment cases in the following sections still own their specific animations. |

### Browser checks

- **Runs and subroutines** · 626 Chromium and WebKit positions. Checked Anoetic Void, Manegarm, B-1001, The Red Room, LEO, prevented stops, Diviner damage and Konjin encountering ice elsewhere. Mycoweb firing Tithe or Whitespace names that ice. Unleash lights the installed copy, Nanisivik Grid can light Archives, and ZATO avoids a second pulse on the departing card.
- **Access and plays** · 608 checks across 19 transitions. Covered repeated HQ accesses, hidden R&D and Ganked!, public remote and Archives notices, Sudden Commandment into another copy and Hedge Fund, faceup and facedown origins, a suspended Sprint, and damage before the operation lands.
- **Board movement** · 748 checks of moves, swaps and hosting, 100 more for stacks, 27 lesson runs and 24 hosting scenarios. Reproduced jumps of 157 and 300 pixels on server changes and a 26-pixel shift on a phone when a hosted strip changed the rig. Checked both seats, scrolling and rapid interruption after the fixes.
- **Scores and status** · 736 checks across 23 transitions. Both browsers, both seats, five live sizes from 320×568 and 568×320 through tablet to desktop, plus forward replay, seek and reduced motion. Covered Kingmaking, Regenesis, Backroom Machinations, Myōshu, Nightmare Archive, Word on the Street with Offworld Office, Jeitinho, Project Vacheron, forfeits, damage and simultaneous status changes. When Sudden Commandment plays Backroom Machinations or Myōshu, the second card adds points while Sudden Commandment itself lands in Archives. Checked the individual values, total and keyboard cancellation.
- **Openings and results** · 132 checks using projected target lists on the table and result fixtures. All ten chapter paintings, Heist headquarters, an early raid flatline, an ordinary result, narrow portrait and landscape, and reduced motion. Only visible server anchors receive beams.

### Engine and replay checks

All 1,752 tests passed. TypeScript, 473 campaign clips and the production build passed. The 1,200-game simulation covered 217,009 decisions, 60 replay checks and 611 observed cards. All 420 bad publicity changes reconciled with the Corp balance. Added replay round trips for simultaneous awards, the negative R&D addition and both of Nihilo Agent’s status changes.

## Pass and shared table animations · December 3, 2026

Reviewed the table animations by the game event or visible change they represent. The browser checks below use engine positions for the affected families. They are not an exhaustive playthrough of every card.

| Interaction | Shared behavior and boundaries |
| --- | --- |
| Run credits, payouts and payments | Pass shows the projected balance. Only bad publicity at run start launches Relay. Perimeter and eligible run events count toward the ticket. A final spend and an expiry have different receipts. Deposit combines simultaneous income by player. Tally keeps costs separate from refunds. |
| Rezzing, derezzing and strength | Blackout now closes ice, assets and upgrades. Pivot, Unlock and the ice flip preserve each seat’s view. Sync rolls visible changes to strength on surviving cards. A boost already in the break sequence gets one roll, and temporary modifiers clearing at encounter end stay quiet. |
| Runs, breaks and hosted cards | Uplink, Tether, Signal, choice links and Circuit can target a hosted card’s tab. Shared tabs combine only like amounts moving in the same direction. A purge keeps Sweep. Redirects, swaps, bypasses, access and run outcomes keep their own cues because each describes a different change to the run. |
| Hands, piles and installs | Deal and Spread handle both seats drawing and follow a final trash, damage or an award. Draws, installs and ordinary transfers share pile locations. Fold, Slipstream, Riffle, Recall, Flash, Shred, Sever and played cards retain their own timing and visibility rules. Only owners and full-info viewers receive private hand handles. |
| Identities and choices | Identity trails now follow searches, recovery, returns, shuffles and sabotage, even when a later choice resolves the ability. Prefer the search result over its shuffle. A public pile can be shown without identifying the private card. Persistent choices link through a shared socket or tab. |
| Other cues | Clicks, memory, tags, damage, trace bids, prevention, priority, turn shifts and match transitions keep their specific meanings. A payment, loss and expiry can all reduce a number. A reveal, rez and access can all show a face. A change in appearance alone cannot identify the action. |

Ran 1,800 checks with both perspectives in muted Chromium and WebKit. The 928 run-credit checks covered 1300×800, 1100×710, 950×680, 768×1024, 390×844, 320×568, 568×320 and 844×390. Checked bad publicity, Perimeter with and without bad publicity, Overclock, Conduit, Funhouse, three-digit pools, two-digit bonuses and stable hand and click controls. Another 128 checks followed Trick Shot through its extra 2₡, the second-run choice, reuse of the balance and final expiry.

The 744 other checks covered 31 transitions at six sizes, including Nico Campaign’s last payout, simultaneous draws, draws after damage and scoring, installs from the heap, hosted abilities, mixed income, strength changes and derezzing overlapping root cards. Checked flights after the camera settled on short screens. Also clicked HQ, Cleaver and Jack out in sequence, opened the credit tooltip, interrupted the effects, rewound, stepped forward in both replay perspectives, sought directly to positions and checked reduced motion and cleanup.

All 1,749 tests, TypeScript, the 473 campaign clip checks and the production build passed.

## Banks · December 3, 2026

Checked 24 game transitions from both seats in Chromium and WebKit at 1300×800, 1100×800, 950×680, 768×1024, 390×844, 320×568, 568×320 and 844×390. All 768 layout checks passed. Covered hosted and inactive programs, console replacements, simultaneous capacity and usage changes, forced trashing, double-digit limits and tags, and room for pile actions.

Installed Mayfly and Pantograph from hand, opened memory help by hover and click, and checked a rapid reversal, rewind, forward replay, seeking from both seats, reduced motion, resizing and cleanup. Kept the fraction visible during the cue and verified that recovering from excess memory does not announce a fresh fill. All 1,375 selected tests, TypeScript, 473 campaign clips and the production build passed.

## Deposit · December 3, 2026

Checked 60 table positions from both seats in Chromium and WebKit at 1300×800, 768×1024, 390×844, 320×568, 568×320 and 844×390. All 1,440 checks passed. Verified separate trails from stacked copies, a single total, final payouts from cards leaving play and large amounts on narrow screens. Direct spending, recurring refills, ordinary gains and refunds keep their own feedback.

Collected from Telework Contract, Regolith Mining License and Pennyshaver and immediately took the next action. Checked keyboard interruption, camera movement, scrolling, resize, rewind, replay from either seat, seeking, reduced motion and cleanup. All 1,374 selected tests, TypeScript, 473 campaign clips and the production build passed.

## Ripple and Transfer · December 3, 2026

Checked 32 table scenarios from both seats in Chromium and WebKit at 1300×800, 768×1024, 390×844, 320×568, 568×320 and 844×390. All 768 checks passed. Covered ordinary actions, purges, discounted and full-price Doubles, Triples, multiple copies, score effects, run taxes, damage and the extra clicks from Otto Campaign after the turn refresh.

Spent clicks to pass Manegarm Skunkworks and immediately chose to leave it in the server. Checked rapid credit actions, silent steps, interruption, rewind, both replay perspectives, seeking, reduced motion and cleanup at normal speed. Verified that Running Hot shares its damage notice on phones and that a right-edge remote keeps the trail on the board. Engine and replay checks cover hidden sources, the charging copy, separate costs and gains, and playback without source records.

## Keyboard shortcuts · December 3, 2026

Played both seats in Chromium at 1380×830, 390×844 and 568×320. Ran and installed at HQ, R&D, Archives and a numbered remote, installed in a new remote and aimed a run event. Verified that an unavailable R&D destination never draws a card. Checked hand review, board abilities, prompt choices, passing, jacking out and discard confirmation against the engine.

Checked live key labels, rebinding, swapping, clearing, persistence, disabling and restoring defaults. Tested browser modifiers, typing, repeated keys, dialogs, lessons, spectating, pending rewinds and the opponent’s turn. Mouse and touch walkthroughs passed at 1440×900, 390×844 and 568×320. All 1,733 tests, TypeScript, 473 campaign clips and the production build passed.

## Pivot and Unlock · December 3, 2026

Played 27 root scenarios from both seats in Chromium and WebKit at 1300×800, 768×1024, 390×844, 320×568, 568×320 and 844×390. All 648 checks passed with artwork from the checkout’s media manifest. Checked all four sleeves, overlapping roots, duplicate remotes, central upgrades, a unique replacement, two simultaneous reveals and counters loaded on rez. Accessing, exposing, installing and derezzing a card did not trigger the effect.

Clicked through a rez, Spin Doctor’s ability and an immediate trash on access. Checked silent passes, rapid successive rezzes, a branch rewind, replay steps and seeks, alternate perspectives and reduced motion. All 1,339 engine, ruling, UI, Heist and spectator projection tests and nine database initialization and release history tests passed. TypeScript, 473 campaign clips and the production build passed.

## Sync icebreaker strength · December 3, 2026

Checked 35 encounter scenarios from both seats in Chromium and WebKit at 1300×800, 768×1024, 390×844, 320×568, 568×320 and 844×390. All 840 checks passed. Covered manual boosts, selected and full breaks, overshooting, incompatible ice, duplicate copies, hosted Living Mural, permanent and spent counters, retained strength, split payments, suspended funding and nine activations in one shortcut. Verified that the compact shield stayed visible on a short landscape board after the mat scrolled.

Clicked through a break and its immediate follow-up, interrupted the animation, chained a manual boost into a break, and checked silent steps, reduced motion, both replay seats, seeking and rewinding in both browsers. All 1,338 engine, ruling, UI, Heist and spectator projection tests and nine database initialization and release history tests passed. TypeScript, 473 campaign clips and the production build passed.

## Tally split payments · December 3, 2026

Played 26 payment scenarios from both seats in Chromium and WebKit at 1300×800, 768×1024, 390×844, 320×568, 568×320 and 844×390. All 624 checks passed. In each browser, 157 splits appeared on the ribbon, 89 over Recent changes and six in the next choice dialog. The other 60 were single-source or unsettled payments. Checked the amounts and order against the receipts, including six payers, duplicate Cezves, a facedown Corp install, automatic and manual funding, locked pools, Overclock, expired credits and Bukhgalter’s refund.

Verified payment and follow-up clicks, interruption, receipt inspection on a short phone, silent steps, completion without moving the ribbon, reduced motion, both replay seats, seeking and rewinding. Older views with no receipt never inferred a split. All 1,336 engine, ruling, UI, Heist and spectator projection tests and nine database initialization and release history tests passed. TypeScript, 473 campaign clips and the production build passed.

## Slipstream discards · December 3, 2026

Played 20 end-of-turn positions from both seats in Chromium and WebKit at 1300×800, 768×1024, 390×844, 320×568, 568×320 and 844×390. All 480 checks passed. Covered one to ten discards, duplicate titles, reversed pick order, a six-card hand limit, scrolled selections, custom sleeves and the next Corp draw. Checked that the other seat sees no private faces or slots and that Recall does not repeat the discard.

Checked pointer selection, interruption, reduced motion, completion, forward playback, rewinding, seeking and older recordings. Replayed Magdalene Keino’s install prompt between the discard and its summary from both perspectives. All 1,334 engine, UI, ruling, Heist and spectator projection tests and nine database initialization and release history tests passed. TypeScript, 473 campaign clips and the production build passed. All 21 local saves were unchanged.

## Fold opening hands · December 3, 2026

Played 22 pairs of engine positions from both seats in Chromium and WebKit at 1300×800, 768×1024, 390×844, 320×568 and 568×320. All 440 checks passed. Covered ordinary mulligans, the Heist lead and pin, a returned title drawn again, both players redrawing together, the Corp’s separate mandatory draw and custom sleeves. Opponents saw only backs. Checked the first frame after the decision panel closed and the new hand spread on short landscape screens.

Checked interruption, reduced motion, completion, replay playback, seeking and rewinding. All 1,333 engine, UI, ruling, Heist and spectator projection tests and nine database initialization and release history tests passed. TypeScript, 473 campaign clips and the production build passed. All 21 local saves were unchanged.

## Shred sabotage · December 2, 2026

Played 30 pairs of engine positions from both seats in Chromium and WebKit at 1300×800, 768×1024, 390×844, 320×568 and 568×320. All 600 checks passed. Covered every Chastushka split, short piles, five cards from R&D with Nga, a mandatory draw with Cacophony, and Time Bomb trashing itself separately. Ordinary trash effects kept their own animations.

Checked custom sleeves, interruption, reduced motion, both replay perspectives, seeking, rewinding and older recordings. Verified that only the Corp and full-information spectators receive the private card details. All 1,331 engine, ruling, Heist, UI and spectator projection tests and nine database initialization and release history tests passed. TypeScript, 473 campaign clips and the production build passed. All 21 local saves were unchanged.

## Orbit ice swaps · December 2, 2026

Played 24 pairs of engine positions from both seats in Chromium and WebKit at 1300×800, 768×1024, 390×844, 320×568 and 568×320. The 480 checks covered Tāo, Ezam, Cordyceps, consecutive Sipa swaps, hidden ice, counters and hosted cards. The cards cleared each other halfway through and landed within one pixel. Live play skipped the flight when both endpoints were offscreen. A single ice move, replacement or install never triggered Orbit.

Checked both replay perspectives, including an offscreen swap in landscape, seeking, rewinding and older recordings. Checked interruption, reduced motion and custom sleeves. All 1,208 engine, ruling, UI and spectator projection tests and nine database initialization and release history tests passed. TypeScript, 473 campaign clips and the production build passed. All 21 local saves were unchanged.

## Switchback run redirects · December 2, 2026

Played 17 pairs of engine positions from both seats in Chromium and WebKit at 1300×800, 768×1024, 390×844, 320×568 and 568×320. Across 340 checks, the arrow landed within one pixel of the intended stop. Covered a forced encounter, being sent back outside Archives, staying at an empty Archives and redirecting straight into a successful run. Staying on the same route and starting a separate run did not trigger Switchback.

Checked interruption, completion and reduced motion. Stepped through replays from both seats on desktop and in both phone orientations, including rewinding, seeking and loading older recordings. All 1,207 engine, ruling, UI and spectator projection tests and nine database initialization and release history tests passed. TypeScript, 473 campaign clips and the production build passed. All 21 local saves were unchanged.

## Flash card reveals · December 2, 2026

Played 24 pairs of engine positions from both seats in Chromium and WebKit at 1300×800, 768×1024, 390×844, 320×568 and 568×320. Checked sleeve ownership, reveal order, duplicate titles and private looks. Mutual Favor used one flight into the grip. Focus Group fit seven cards on both small phone layouts. All 14 cards in the larger example were inspectable in order in Recent changes. Burner flipped its three choices in place. Spark of Inspiration kept all six cards available for inspection alongside the single legal install.

Checked interruption, completion, rewind, reduced motion and opening the card inspector. All 1,205 engine, ruling, UI and spectator projection tests and nine database initialization and release history tests passed. TypeScript, 473 campaign clips and the production build passed. All 21 local saves were unchanged.

## Riffle, card transfers and release notes · December 2, 2026

Played 19 recorded interactions from both seats in Chromium and WebKit at 1300×800, 768×1024, 390×844, 320×568 and 568×320. Spin Doctor shuffled zero, one and two cards. Harmony AR Therapy shuffled five. Sprint, Mutual Favor and Scapegoat covered cards leaving a hand, a search with and without a find, and a return followed by a shuffle. Verified the right sleeves and hand arrivals, recovery with unchanged pile sizes, end-turn discards, a top-deck placement, interruption, natural completion, rewind and reduced motion. Ordinary draws and sabotage kept their own animations. Checked simultaneous pile labels for overlap in both browsers.

All 1,202 engine, ruling, UI and spectator projection tests and nine database initialization and release history tests passed. TypeScript, 473 campaign clips, the production build and 21 unchanged local saves passed. Opened **What’s new** on the restarted local server and checked **Follow the cards** at 1200, 390 and 320 pixels wide.

## Recall returns from play · December 2, 2026

Checked both seats in Chromium and WebKit at 1300×800, 768×1024, 390×844, 320×568 and 568×320. Twelve return scenarios covered F2P, a hosted program, Reprise on rezzed and unrezzed ice, remote removal, simultaneous Botulus trash, a Project Yagi-Uda swap, returns to the stack and Rejig’s follow-up install. Checked duplicate copies, public faces turning over, hidden sleeves, hand placement, offscreen piles, interruption, completion, rewind and reduced motion. Drawing a second Conduit did not trigger Recall.

All 1,197 engine, ruling, UI and spectator projection tests passed, including private swaps and replay import. TypeScript, 473 campaign clips and the production build passed. All 21 local saves were unchanged.

## Detour ice bypass · December 2, 2026

Checked the Runner and Corp seats in Chromium and WebKit at 1300×800, 768×1024, 390×844, 320×568 and 568×320. Engine positions covered Malandragem, bypassing the middle of three ice, S-Dobrado starting and bypassing in one decision, and both Capybara answers. The marker waited for Capybara and followed the rail in either direction. Blackout kept its own caption. Breaking with Cleaver and passing unrezzed ice kept the straight path.

Checked interruption, quiet updates, normal completion, rewind, restore and reduced motion. All 870 focused tests passed, including the delayed pass and imported S-Dobrado replay. TypeScript, 473 campaign clips and the production build of the isolated changes passed. All 21 local saves checked unchanged.

## Blackout ice derez · December 2, 2026

Checked both seats in Chromium and WebKit at 1300×800, 768×1024, 390×844, 320×568 and 568×320. Five engine scenarios covered Tranquilizer gaining its third counter, the same effect in a three-ice stack with two hosted programs, Élivágar Bifurcation, Knowledge Seeker purging and derezzing, and Lightning Laboratory derezzing two ice together. The light stayed within each exposed strip. Crowded strips omitted the caption.

Checked the Runner’s sleeve view and the Corp’s striped face, access to hosted cards mid-animation, a quiet priority pass, immediate re-rez, restoring a position, normal completion and reduced motion. All 794 focused tests passed, including a check that derez history names the previously public cards without naming subsequent changes to hidden cards. TypeScript, 473 campaign clips and the production build passed.

## Sweep virus purges · December 2, 2026

Checked both seats in Chromium and WebKit at 1300×800, 768×1024, 390×844, 320×568 and 568×320 with snapshots from the engine. Covered the three-click purge, Mavirus, Cyberdex Sandbox and Knowledge Seeker. Two Botulus copies on one piece of ice shared one loss badge while the ice showed its own loss. Revolver kept its power counters. When the rig and divider were both offscreen in short landscape, the Corp’s change history showed the total without moving the board.

Checked interruption, cleanup, a backward step, reduced motion, zero counters with and without a trash reaction, and ordinary counter loss without a purge event. All 793 focused engine, UI, ruling and spectator tests passed, including import of itemized and older purge recordings. TypeScript, 473 campaign clips and the production build passed. All 21 local saves checked unchanged.

## Homing tag feedback · December 2, 2026

Checked both seats in Chromium and WebKit at 1300×800, 1120×850, 1024×768, 768×1024, 390×844, 320×568 and 568×320. Engine snapshots covered rezzing Ping on HQ for a first and second tag, then separate cases paying to remove one of two tags or the last tag. Verified the crosshair lands on the count, the caption fits or the receipt lights up, and a click interrupts the effect. Also checked a receipt with no public card handle, natural cleanup, loading a tagged position, stepping back and reduced motion.

In Chromium, compared all 22 Runner identity headers before and after a tag at seven panel sizes, with a long player name and two counters. The marker stayed at least 7 px inside the edge. No name, reminder, counter or score moved. Panels under 224 px and panels with the expand button omitted it.

All 234 focused tests passed, including public and private tag sources, missed changes, prevention, identity effects and replay coverage. TypeScript, 473 campaign clips and the production build passed. All 21 local saves checked unchanged.

## Shockline damage · December 2, 2026

In Chromium and WebKit, checked both seats at 1300×800, 390×844, 568×320 and 320×568 using game snapshots. Karunā hit once, twice in quick succession, and twice within one update. Hypoxia reduced the grip limit and End of the Line trashed four cards. On the Runner’s phone the jack-out prompt left only the tops of the grip cards visible. Those cards still lifted into view with separate names. The Corp and boards with the grip offscreen used the grip counter. Checked immediate input, completed flights, reduced motion and the combined two-hit summary.

The 212 focused tests include replay import, damage prevention, duplicate ice and private damage sources. TypeScript, 473 voice checks and the production build passed. All 21 local unfinished saves verified unchanged.

## Sever trash animation · December 2, 2026

Checked the table in Chromium and WebKit at 1300×800 and 390×844 with engine snapshots for Fermenter, a paid Regolith trash that closed a remote, Game Over trashing three programs, and a facedown ice replacement from both seats. The Runner saw two halves of a card back and no face art. The Archives pulse landed within one CSS pixel of the settled icon. The folded Heap label stayed by the Runner. Verified cleanup after a tap and after a complete flight, and no flight with reduced motion.

## Mobile gameplay · December 2, 2026

Played Hard Anarch against Hard Jinteki on a disposable Bun server with the built client in Chromium. The viewport was 390×844 at 3× pixel density with touch input, 4× CPU throttling, Steady animations, muted output and 1.02 seconds between decisions. The Runner won 8–2 on turn six. All 89 revisions matched across the detailed traces, including the same four steals, one Corp score, damage, 17 draws and ten installs. The Runner used 48 direct taps and sent five other decisions through a second connection for the same seat.

All three detailed traces kept ambient art off and the full board animations on. The browser recorded the match from opening hands through the result, with a CPU profile, per-revision motion samples and the Chrome timeline enabled. The original is `d51d196`. The first optimization in `e50424c` kept the background flash but lost the white glow on credits and clicks.

| Browser work across the match | Original | First optimization | Restored glow |
| --- | ---: | ---: | ---: |
| Main-thread task time | 71.79 s | 27.47 s | 30.45 s |
| Style recalculation and layout time | 44.40 s | 11.33 s | 12.79 s |
| Layouts | 10,441 | 2,131 | 2,126 |
| Paint events | 49,842 | 17,320 | 17,277 |
| Raster tasks | 50,900 | 24,315 | 24,172 |
| Dropped-frame events | 1,819 | 593 | 656 |
| Drawn frames | 10,859 | 11,382 | 11,399 |
| Time to the second animation frame, 95th percentile | 104 ms | 104 ms | 116 ms |

The first optimization moved highlights on cards, turn banners, scores and resource counts to fading layers. It also let the board and recent changes render together. The flights, curved run trails, counter circuits and action timings stayed intact.

The restored effect paints the new credit amount or click diamonds in white on the highlight layer and fades its opacity. The underlying controls stay interactive. Paint count was 0.2% lower than the first optimization and 65% lower than the original. Each column represents one run. Small differences in timings and counts can vary between runs.

To isolate the resource animation, each version of the table displayed the same four consecutive **Gain 1 credit** actions, 600 ms apart. Each series started with four clicks and five credits and ended with zero clicks and nine credits. The browser recorded 4.12 seconds per series with the same touch, CPU and motion settings. We rotated the build order across three rounds. These are the medians.

| Four credit gains | Original | First optimization | Restored glow |
| --- | ---: | ---: | ---: |
| Main-thread task time | 1,187 ms | 276 ms | 253 ms |
| Layouts | 388 | 13 | 13 |
| Paint events | 1,409 | 229 | 223 |
| Raster tasks | 1,329 | 155 | 153 |

The isolated test showed no consistent cost for restoring the glow. The full match took longer on the main thread in the final run than in the first optimized run. A single comparison cannot attribute that difference to the glow.

The lighter profiler below recorded the same game in each mode at the first optimization. Each run lasted about 96 seconds and produced decision digest `3d930bacffc8df8a`. This fast pace leaves little time for the table to settle between plays.

| Motion setting | Main-thread task time | Paint events | Drawn frames |
| --- | ---: | ---: | ---: |
| Full motion, animated artwork (default) | 29.11 s | 17,406 | 11,486 |
| Full motion, still artwork | 26.51 s | 17,362 | 11,396 |
| Reduce motion | 4.54 s | 891 | 292 |

Animated artwork stays on by default. The difference between the first two modes grows while waiting because rain and other ambient effects keep drawing frames. To stop these loops while retaining play animations, turn off **Animate backgrounds and card art**. For the lowest activity, use **Reduce motion**.

Chromium and WebKit kept all 532 sampled flashes aligned with their controls. No flash intercepted taps or remained after the effects finished. Also verified saved artwork choices, device and game motion preferences, and 180 replay seeks across portrait, landscape and desktop views.

On the paired boards, both browsers showed the updated amount and exactly one matching set of highlighted diamonds after rapid payments, gains, a turn change and the step from 9 to 10 credits. Checks included an install from hand, an R&D run and steal, and reduced motion. Payment sequences and all nine guided lessons passed at 390, 568 and 1440 CSS pixels wide.

To repeat the match, use the [Chromium setup](CARD_AUDIT.md) and run the following from the game directory. The [profiler](tests/audit/mobileMatch.mjs) reports aggregate timeline counts without retaining a raw trace or sampling JavaScript stacks. Check the decision digest, tap count and score before comparing runs. These measurements depend on browser version, refresh rate and machine load. They cannot measure a phone’s battery drain.

```sh
npm run build
./with-bun ./postgres run node --experimental-strip-types tests/audit/mobileMatch.mjs
./with-bun ./postgres run node --experimental-strip-types tests/audit/mobileMatch.mjs --still-art
./with-bun ./postgres run node --experimental-strip-types tests/audit/mobileMatch.mjs --reduced
```

## Mobile idle work with animated artwork off · December 2, 2026

Compared the production build before and after the idle-work changes with Chromium emulating a 390×844 touch device at 3× pixel density. Used the [muted browser harness](tests/audit/muteAudio.js) with normal play animations. The after column uses still artwork, now an optional setting on phones. After each interaction settled, recorded 2.3 seconds of the Chrome performance timeline. The rules page provided a static reading comparison.

| Screen | DrawFrame events before | DrawFrame events after |
| --- | ---: | ---: |
| Home after changing mode | 276 | 0 |
| Deck workshop, My deck | 277 | 0 |
| Imported replay, paused | 277 | 0 |
| Corp turn awaiting input | 277 | 0 |
| First lesson awaiting input | 276 | 0 |
| Rules page | 0 | 0 |

The lesson dropped from 554 paint events to zero. The home and live table samples each dropped from 23 timer callbacks to zero after a tap. A separate 36.5-second recording of the connected Corp board had no paints, drawn frames, animation callbacks or JavaScript timer callbacks. The audio context slept and reloading restored the same position. WebSocket protocol heartbeats continue. These are browser activity measurements. Measuring battery drain during play, campaign dialogue or music requires a physical device.

On entry to the workshop, images and resources requested by CSS totaled 0.63 MB, down from 3.82 MB. In Chromium and WebKit, the narrow layout waited until Catalog opened to load its thumbnails. Searches and the 700 px scroll position survived switching tabs. Checked the artwork toggle, reduced motion, saved settings and rotation at 390×844, 844×390, 1024×768 and 1440×900. All 41 home, campaign and Heist scenes loaded as still paintings on emulated phones. The desktop versions kept their moving layers.

The [multiplayer presence check](tests/server/lobbyChat.test.ts) uses two server replicas. Opening an unrelated tab or closing one of two tabs for the same opponent leaves the room unchanged. When the last tab closes or the opponent returns, the host sees the new status.

## Active choices, payouts and mobile launch · December 2, 2026

Installed Boomerang on Brân 1.0 with two Trieste Model Bioroids in separate remotes already pointing at it and two Botulus copies hosted on it. Both players could inspect all three choices and both attachments before and during the encounter. A first pass found that the label could intercept the click meant to mark the ice. Repeated the same play at 1440×900, 768×1024, 844×390, 568×320, 390×844 and 320×568 after moving the label clear of the center. All 24 [hosted-card walkthroughs](tests/audit/hostedSequences.mjs) passed, including this interaction at three widths.

Bankhar’s first encounter on the chosen server displayed and dealt 1 net damage. The second Palisade ended the run. Checked R&D and an occupied remote from both seats on desktop and phone. The [engine tests](tests/engine/persistentChoices.test.ts) cover reinstallation, overlapping choices and the private campus. Checked six spectator perspective switches and eight replay viewpoints, plus keyboard focus, reduced motion and concealed ice in Chromium.

[Automatic credit effects](TRIGGER_FEEDBACK.md) were checked from both seats with Makler and Bukhgalter. A queued scroll on the short landscape board had been clearing the cue before it appeared. Verified the fix at 1440×900, 390×844 and 568×320.

The home-screen guide passed 14 Chromium scenarios. These included iPhone and Android browser emulation, dismissal and reload, standalone launch, narrow desktop, a touchscreen laptop and existing dialogs. Chromium accepted the manifest and all icon sizes. Physical-device installation remains untested.

TypeScript, 473 campaign clips, the production build and all 1,629 tests passed with PostgreSQL. The build reported 653 cards and 864 rulings, with 859 covered by passing tests, five documented exceptions and zero missing.

## Hosted cards on crowded boards · December 2, 2026

All 21 [hosted-card walkthroughs](tests/audit/hostedSequences.mjs) passed in Chromium. With two Botulus copies on Whitespace, the Runner spent the second one, picked a subroutine, saw its zero counter and used the first copy for the other break. The Corp could inspect both copies. In a separate position with a Tranquilizer, two Botulus copies on Palisade and another Botulus on the adjacent ice, only the chosen copy paid.

Checked both seats at 1440×900, 768×1024, 390×844, 320×568 and 568×320, using emulated touch on phones. All 50 ordinary inspections and 20 checks of adjacent sockets at rest or during an encounter opened the intended list without a game command. Twenty hover previews cleared their sources. All 24 long presses opened a preview without sending a move. A facedown card under Read-Write Share stayed hidden from the Corp.

Dragged onto stacked ice and onto Hackerspace, including a host offscreen in a twelve-card rig. Holding at a scroll edge kept the chosen ice under the pointer. Pressing a socket and releasing on another part of the server no longer started a run. Checked taps during both kinds of arrival animation, plus **Host here** and inspection on occupied faceup and facedown ice. The [server regression](tests/server/runDrops.test.ts) checks the discount, rejects invalid hosts and rewinds to the original choice.

TypeScript, 473 campaign voice clips, the production build and all 1,620 tests passed.

## Card preview placement · December 2, 2026

In a Bellona access from R&D at 3440×1440, the horizontal gap from the access card to its 375×525 preview fell from 2,670 to 36 pixels. The preview sat 12 pixels outside the decision panel. Both choices and the rules stayed visible.

Chromium checked 79 table hovers at nine sizes from 320×568 to 3440×1440, including ice, a stacked copy, a hosted program, the score area and the Heap. Another 48 hovers covered Workshop rows, gallery cards, decklists and guide references. Images stayed on screen and clear of the source, quantity controls and close buttons. Touch holds on three phone layouts pinned the card and dismissed without sending a play. TypeScript, campaign audio verification and the production build passed.

The [hosting walkthroughs](HOSTING_AUDIT.md) exposed a missed second selection when the chooser moved Fermenter into Botulus’s old slot. At 568×320, five of ten rapid follow-ups failed before the fix and all ten passed afterward. Four additional runs exercised same-position double taps and reopening the picker on portrait and landscape phones. All 18 hosting walkthroughs passed.

## Deployment safety and database use · December 2, 2026

The read-only storage audit used this checkout's PostgreSQL database before the upgrade. It contained 41 games and 1,849 recorded positions. These measurements describe a development sample. The [service dashboard](monitoring/README.md) measures production separately.

| Local data | Measured allocation | Change for new activity |
| --- | ---: | --- |
| Recorded positions | 5.71 MiB of 7.99 MiB in game tables | Compress each position independently at DEFLATE level 6. Clear discarded positions, inputs and AI memory after a verified rewind. |
| Decisions | 760 KiB | Reuse identical AI checkpoints with one direct reference on the same branch. |
| Retry receipts | 760 KiB | Keep 512 per owner for about an hour. Reject repeated free play, unchanged readiness and duplicate votes. |
| Match rows | 624 KiB | Keep resumable games and the existing replay and result lifetimes. Coalesce off-turn timing preferences. |

The allocation includes indexes and out-of-line data. Recompressing the same 22,466,385 decoded bytes with Bun 1.4.4 produced 5,015,375 bytes at level 1 and 3,694,709 at level 6, a 26.3% payload reduction. All 1,849 positions round-tripped byte for byte. Mean encoding time was about 21 and 41 microseconds respectively in one local run. Levels 3 and 9 produced 3,858,284 and 3,651,634 bytes. Existing recordings were left in place.

Following parent links from each saved head identified 242 abandoned positions holding 436,160 compressed bytes. Comparing each decision with its actual parent found 1,476 repeated AI checkpoints out of 1,734 decisions, totaling 335,309 bytes of duplicate text before reference overhead. These categories overlap. The byte counts do not predict physical disk space returned by PostgreSQL.

Two-replica regression tests cover forged session cookies, separate guest capacity, linked Google sign-in during a password lockout, name reuse, private off-turn controls, cold replay, and retries across eviction and shutdown. A branch test restores AI state through a direct checkpoint reference after restart, plays a different move, then returns to the opening. Bug reports can still identify the discarded move.

All 1,619 Node tests passed with PostgreSQL and three workers. Bun passed its 1,320 rules tests and 22 additional server checks. Type checking, voice checks, the browser build, dashboard validation and 21 dashboard and deployment tests passed. After the local upgrade the server served the built JavaScript and CSS byte for byte and its guest handshake matched the manifest. All 1,849 pre-existing local positions remained intact.

## Heist opponents and moving paintings · December 2, 2026

The [opponent study](bench/heist-corps.md) covers 5,760 simulated three-raid heists and 64 fresh careers. Regression checks cover all 75 identity, strategy and ice combinations at four security levels, replay, knowledge available to the AI, discovery on a loss and best clears by division. All 1,650 tests passed with PostgreSQL, along with type checking, the 473-clip voice audit and the browser build.

Chromium and WebKit exercised 38 interface states at 37 and 29 viewport sizes respectively, including both orientations of iPhone Duo. These 2,508 checks used emulation. Inspect Corp files with an empty and a completed record, turn a phone sideways after the first raid and check that the bottom bar stays below the map and the selected loadout.

Review the 18 paintings with animation on, with the game’s reduced motion setting and with the operating system preference. At 382×580, 594×368, 951×585 and 1280×720, map controls stayed still and survived a failed request for a background layer. For changes to the art, also inspect several points during each movement at full resolution. Check the wall outside the koi, the bridge and lift cables, the eyelids during a blink, the Vault latches and both ends of each boat crossing. Hide the wake canvas on Floodplain and check that the moving hull and struts carry no strip of painted foam. Restore the canvas and check both points of contact as the bow pitches. Foam should remain in the water through a turn and fade after the boat passes.

## Heist roster, careers and responsive layouts · December 2, 2026

The [roster study](bench/heist-roster.md) covers 72 complete automated careers, 4,608 paired comparisons of shared and mastery kits, and two 12,288-attempt comparisons of faction kits. The pilot typically earned the last recruit on heist 24 and the last mastery kit on heist 36. Human progression speed is unmeasured. Rules tests exercise each of the 144 legal Runner and signature combinations, sideboard presets, raid progression, durable unlocks, replayed debriefs and rejected starts.

### Screen checks for future Heist changes

Use the [responsive UI checks](#responsive-ui-checks) with a new profile and a fully recruited profile. Resize the same session between portrait and landscape so previous selections, the map and the sticky action bar have to adjust in place.

1. **Fresh profile.** Check the Safehouse, locked Runner, mastery list, guide, first map, reward details, mulligan, live board, all three raid receipts, both later forks, equipment, finale result, debrief, next plan and sideboard. Complete a real guest heist, reload after banking a kit, choose Esâ and confirm that Running Hot starts in hand when pinned.
2. **Full roster.** Check the staffed Safehouse, earned kits, Arissana’s dossier, signature picker, Muse route, full sideboard and MuslihaT with Prognostic Q-Loop. Inspect locked cards separately from choosing an unlocked one.
3. **City and routes.** Check records, shared kits, a contact, and the opening route and deck inspector on each of the four maps. Include late deals with Audit and a lender.
4. **Acceptance.** The Safehouse fits without scrolling. Pins stay inside the artwork and clear of each other. Selectable sites sit above the sticky actions on short landscape screens. Buttons avoid safe areas. Inspectors can scroll inside a pane. No dialog crosses a hinge, and stacked panes scroll independently.

The final pass covered 36 checkpoints in 29 WebKit and 37 Chromium layouts, 2,376 layout observations. The build, TypeScript, voice checks and 1,633 game tests passed. Guest games used isolated local schemas and the actual game server. The browser pilot played the cards. The other profiles used prepared collections. These are viewport and geometry checks with screenshot review. WebKit 26.5 emulation cannot certify Safari 27.1 on physical hardware. Safari’s segmented layouts depend on optional developer features, so the single-screen fallback was checked at all ten Duo sizes too.

## Four Heist maps · December 2, 2026

The [district trials](bench/heist-districts.md) compare 9,600 matched deals per tier, split across four maps. At Security IV choosing a route with earned R&D reports improved on preplanning by 6.85 points in the Underway, 7.88 at the Beanstalk and 9.61 on the Floodplain. After the last Switchyard change, 265 Underway navigators changed their second raid. Of those, 96 won only when adapting and 31 won only when preplanned.

All 1,612 tests passed against PostgreSQL with three workers. They cover the legal routes, through lines versus local trains on the same map after reloading, locked and isolated systems, freight credits, legal contact leads and actual breach sequences. TypeScript, the 473-clip verification and the production build passed.

Chromium checked 11 opening selections at 12 widths from 320 to 1920 pixels, including keyboard, pointer, touch, loaded art, label bounds and overlapping pins. Middle and final route checks covered ten widths. Guests played all three new districts, both Beanstalk branches and the introductory Warehouse through debrief and reload. The credit previews matched the actual opening pools. The server on port 4310 reported Heist edition 19 and the tested browser release, and served all 18 scene files byte for byte.

## Instant rewinds · December 2, 2026

All 1,608 tests passed against PostgreSQL. Across 1,000 sampled games (175,742 decisions, 50 replayed with reordered menus), the visibility audit found no instant rewind across a draw, reveal, damage, newly visible opposing card or newly exposed deck position.

Chromium covered 24 scenarios at 320×568, 390×844, 568×320 and 1440×900. Two seats saw single and multi-step rewinds, accepted a request across a draw and declined one involving a private R&D choice. The latest notice survived reload and an open chat kept its draft. In Heist, rewinding an install and a credit restored the grip, rig, clicks and credits while keeping the draw locked.

## Scouting the last fork · December 2, 2026

The [paired route study](bench/heist-grid.md) covers 4,800 matched starts each at Security I and IV. The same pilot routing on earned R&D reports beat a preplanned route by 3.42 and 8.10 percentage points respectively. Shuffling reports only for navigation eliminated the gain. All three Runners benefited. A separate fallback based on known central guards showed an uncertain gain.

The full PostgreSQL suite passed all 1,600 tests with three test workers. Type checking, voice verification and the production build passed. Chromium checked dawn and dusk in the Safehouse and on the river. The opening maps covered 12 sizes from 320×568 through 1920×1080. A crossing from Vault to Relay locked Exchange, previewed barriers at −3 and sentries at +3, then showed the same change in finale equipment. A fresh guest played the introductory route through debrief and reloaded the saved collection.

## Interchangeable card choices

The [picker audit](CHOICE_AUDIT.md#interchangeable-copies--december-2-2026) followed all 22 printed searches and sampled related effects. In Chromium at 390×844, 568×320 and 1440×900, Self-modifying Code offered 44 programs as 15 choices. Filtering by subtype, clearing an empty result and installing one copy left the other two in the stack and charged the correct cost. Walkthroughs also covered Mutual Favor, Secure and Protect, positional selection with Architect Deployment Test, Touch-ups, Harmony AR Therapy, Gachapon and two identical agendas in Archives.

The interaction audit starting at seed 362100 checked 676,992 offers over 114,038 decisions with zero routing failures. It counted 345 interchangeable copies behind existing tiles. It encountered 603 of 653 cards. All 600 random games completed and all 30 sampled replays restored the same result with menu order reversed.

All 1,600 tests passed twice with local PostgreSQL after one guest authentication test encountered a broken socket on the initial run. That test also passed in isolation. TypeScript, 473 campaign clips and the production build passed. The build reported 859 covered rulings, five existing exceptions and zero missing.

## Smart choices, Archives and encounter stops

The [run audit](RUN_AUDIT.md#when-a-pause-helps) and [reaction audit](REACTION_AUDIT.md) cover bypass costs, conditional abilities that become usable mid-window, saved orders and consequential forced choices. Chromium walkthroughs used separate Corp and Runner tables at 390×844, 568×320 and 1440×900. The Runner saw Palisade’s unbroken instruction before continuing, could open Self-modifying Code without paying and could install Cleaver to break the ice. With no affordable destination, Bravado warned before play and explained Cold Site Server’s toll afterward.

The 21 additional Archives and bypass walkthroughs included blank and mixed piles, a hidden root, alternate access tools and both one and two available bypasses. The regular run, trigger, order, prevention, hosted-card and payment walkthroughs passed at all three sizes.

All 1,593 tests passed with PostgreSQL. TypeScript, the 473-clip check and the production build passed with rules fingerprint `2-7f8f6551065f737e`. The build reported 859 covered rulings, five existing exceptions and zero missing. Random play (700 games starting at seed 991900), Hard AI (320 starting at 517000) and all windows with manual funding (150 starting at 4001) completed 310,451 decisions with zero errors. All 58 sampled replays restored the same final frame with the menu order reversed. Simulations exercise many combinations without proving every possible order.

## One crossing in New Angeles · December 2, 2026

The [river route trials](bench/heist-river.md) compare all six paths, three ways to reroute after raid 1 and a planner trained on public job, loot and system values. On 1,200 unseen Security IV deals, the planner won 562 versus 520 with the earlier reward priorities. Most of the extra wins came from Zahya. None of the three simple reactions to first-raid results gave a reliable gain.

All 1,561 tests passed on a snapshot with the heist changes alone. The shared checkout passed 1,589 tests, TypeScript, the 473-clip audit and the production build. The route tests cover both banks, a lost crossing, skipped upgrades, Safehouse leads and a server reload that refuses a second crossing.

Chromium exercised opening maps on heists 2, 3 and 7 at 12 sizes between 320×568 and 1920×1080, including keyboard, pointer and touch controls. A fresh guest played Warehouse → Test lab → Relay → Headquarters, banked a signature and reloaded. A second guest previewed both routes from the Vault, crossed to Relay, lost that job and had to take Exchange. The final equipment screen showed Switchboard from the blocked Evidence room and no systems from the first two bypassed sites. The local server on port 4310 reported edition 17 and served the rebuilt browser bundle, all four city paintings and the eight location scenes.

## New Angeles map, Exchange and Vault · December 1, 2026

[Two hand-played jobs and 720 full-route simulations](bench/heist-results.md#new-angeles-sites-and-systems-edition-16) cover both new objectives, the extra Vault guard and all ten systems changing hands. [Matched reward comparisons](bench/heist-systems.md#three-raids--december-1-2026) isolate the value of refitting the deck for Slipstream.

All 1,558 tests passed with PostgreSQL, along with TypeScript, the 473-clip audit and production build. Two simulation fixtures now supply the specific scouting reports they test. The replacement test constructs an unknown installation explicitly because the Corp can rez all the remote cards before the first Runner decision.

In Chromium, selected all four sites on heists 2, 3 and 7 at 12 sizes from 320×568 to 1920×1080. Checked map marker bounds and overlap, loaded art, text overflow, mouse and keyboard previews, Enter and touch selection. A separate 14-size guest walkthrough covered the first Warehouse, both route changes, lead and pin choices, the skipped system, finale equipment, debrief, banking and reloading. The three planning screens fit 1280×720. Phones stack the map above the briefing and scroll with the action bar pinned. Long debriefs can also scroll. After restart, the local game on port 4310 served the tested release, page, manifest, scripts, styles, nine new scene images and eight new card faces with matching embedded artwork.

## Three raids, opening leads and factual intel · December 1, 2026

[Hand plays and balance trials](bench/heist-three-raids.md) include three paired routes, extra manual branches, 720 paired length comparisons and 1,440 deals played under three lead policies. The suite covers the third destination, unearned leads, deterministic opening hands, the last loot swap, all four lost systems, tracked central breaches, debrief and the original kit’s record. All 1,550 tests, TypeScript, the 473-clip voice audit and the production build passed.

Ran the fresh guest Warehouse → Test lab → Relay → Headquarters route on a disposable Chromium profile and database. Changed leads and pins, checked the skipped upgrade on route change, checked that the new lead tooltip named the pickup, opened the intel dialog, banked one signature and reloaded into the second planning screen. Layout checks covered 14 viewport sizes from 320×568 to 1440×900. Six additional first-heist and veteran lead changes survived an actual redraw in the browser. Verified 162 combinations of Runner, plan, main ice and security plus partial reports and touch tooltips. The 720p Safehouse fits without page scrolling. Mobile planning and debrief can scroll, with the action bar pinned. The server on port 4310 reported edition 16 and served the checked assets.

## Match openings, results and sound · December 1, 2026

Chromium exercised 52 table flows at six viewport sizes, from 320×568 portrait and 568×320 landscape to 1280×800 desktop. The app used real engine board snapshots with local network fixtures. Checks included fresh deals and rematches, single-click Keep during the deal, two campaign seats, short raids, Headquarters, early heist endings, final board, replay, resume and fresh finishes after rewind. A separate 24-case check measured the vertical portrait cut and the horizontal landscape cut for both seats across all six sizes. Another 16 multiplayer checks covered fresh waiting-room deals, direct resumes, final-board review and public spectating. Result layouts also covered multiplayer offers. These checks do not measure network latency.

Six additional checks rotated a phone in both directions during skirmish, campaign and Warehouse openings. The cut reoriented, the deal cleared, Keep fired once and the result stayed usable when rotated back.

The Web Audio offline renderer exercised the six match cues at different playback speeds, with reduced motion, cancellation and mute. A skipped transition released only its own audio. The renderer verified the resulting signals, without a listening panel or device-speaker comparison.

## Heist tooltips and finale intel · December 1, 2026

Checked result and route screens with a first Warehouse win, a nonterminal loss and a veteran heist in Chromium. The result separates the Corp’s plan from its main ice class. Scouting prompts appear for missing reports only while there is a raid left. Tested mouse previews, keyboard focus and Escape, touch taps, card inspection, and the sideboard and opening picker. Source labels did not change the pin or open the editor. Layout checks covered 14 viewport sizes, including 320 × 568 and 568 × 320.

Rendered 162 report fixtures covering all three Runners, nine Corp plans, three ice classes and Security I and IV. Checked native and alternate breaker advice and missing reports. These fixtures test what players see, not win rates. The game suite passed all 1,545 tests. TypeScript, the 473-clip audit and the production build passed.

## Opening choices after a raid · December 1, 2026

Walked three guest profiles through the first raid in Chromium. On the first Warehouse win the result and picker agreed on 3 → 8 choices. Swift contributed Bravado and Trick Shot. The three spare breakers came from finishing the raid. A Corp win by agenda points produced 3 → 6 and no loot. A veteran heist showed alternate breakers separately. The rules checks also cover all three Runners, the second raid, and Bankhar adding only one new choice when AirbladeX is already in stock.

Checked the result and picker with motion on, the system reduced-motion preference, and the in-game Reduce motion setting. The reveal stayed still when changing routes or pinning a different card. Checked the keyboard path to the last breaker, the skipped site’s consequence after switching routes, and that the next-raid action stayed on screen at all 14 viewport sizes from 320 × 568 to 1440 × 900, including 568 × 320 landscape. On small screens, a long loss explanation scrolls while the action row stays in reach.

All 1,545 tests, TypeScript, the 473-clip audit and the production build passed. The local server on port 4310 served the checked HTML, JavaScript, stylesheet and manifest. The browser fingerprint matched on a fresh connection.

## One-line identity reminders · December 1, 2026

Checked all 57 public identity faces from both seats across 13 viewport sizes in Chromium, including 320 × 568, 568 × 320 and 1440 × 900. All reminders fit on one line with the game fonts loaded. Both sides saw all 57 longer variants at 1366 × 768 and 1440 × 900. Checked inspection, activation, reduced motion, player details, hidden campuses, and changing viewport sizes and identity faces without losing the correct label. On the smallest phone, Ryō uses “Phoenix” when the full title would overlap the player details control. At 568 × 320 the replay rail now fits without scrolling.

The new heading keeps the existing score track width. Its extra vertical padding trades one visible scored card for legibility in some full rails. For example, a game with six one-point agendas on each side at 1440 × 900 shows four cards across the rail, down from five. The other cards remain available from the score track. In the same fixture, the 1366 × 768 layout still shows three. The compact rail is 6 px taller.

All 1,544 tests passed, along with TypeScript, the 473-clip audit and the production build. Verified the HTML, JavaScript, stylesheet and manifest served on port 4310 against the built files and the browser fingerprint on a fresh connection.

## Compact identity headers · December 1, 2026

Checked all 50 identities and 57 public faces in Chromium at eight viewport sizes after font loading. The short name and reminder fit every seat. At 390 × 844, 52 of the 57 wide reminders fit the 143 px line. Compared the old and new layouts in ten viewports with live, replay, campaign, tutorial, spectator and long-name cases. At 390 × 844, the Corp score segments went from 42 to 129 px wide and the Runner’s from 42 to 76 px. No measured track narrowed. Live player panels fit without scrolling. At 568 × 320 the replay rail still scrolls by 5 px, down from 16.

Checked activation, inspection, responsive labels, counters, keyboard access, recent-change animations and reduced motion. Ran Earth Station through a paid flip, a successful HQ run and its automatic return at eight viewport sizes. The activation became a passive explanation without shifting the score. Projection tests cover Earth Station’s current action and the secrecy of Méliès U’s campus. The coverage test requires reminders for newly added public identity faces.

All 1,544 tests passed on the final run, along with TypeScript, the 473-clip audit and the production build. An earlier run saw a single EPIPE on the public guest cookie test. It passed in isolation and on the full rerun. Verified the server on port 4310 against the HTML, script, stylesheet and manifest on disk, plus the browser fingerprint on a new connection.

## Identity abilities on the board · December 1, 2026

All 1,542 tests, TypeScript, the 473-clip audit and the production build passed. The tests cover legal activation and once-per-turn status, source attribution, hidden cards returning to hand, and replay import and resume. The server on port 4310 returned the built HTML, JavaScript, stylesheet and manifest byte for byte. A fresh guest connection reported the same browser fingerprint.

In Chromium, played through Built to Last advancing the same card twice, Vic paying to draw, and Precision Design scoring and retrieving a card. Checked both seats across desktop, tablet, portrait and landscape phones, including 320 × 568 and reduced motion. Only the first advance paid out. The opponent could see a card return to HQ without seeing its name. Phone captions stayed inside the player panel. Checked the separate inspect and activate targets, Quick play off, read-only views, and identity choices made by the opposing player. The two larger identity layouts are design previews only.

## Heist layout review · December 1, 2026

The first Warehouse now fits at 1280 × 720 and 390 × 844, including the opening hand and the footer. A 320 × 568 phone scrolls vertically. The target card keeps its server and type on one line, even on the two-column layout at 641 px. Fresh and veteran Chromium guests reached Headquarters. Checked inspecting Switchboard, changing a sideboard pin, swapping equipment, banking a signature, reloading, and planning with all five contacts. TypeScript, 473 campaign clips, the production build and all 1,533 tests passed.

For future heist UI changes, check the actual layouts after the fonts load. A page that fits horizontally can still split a short label or put a control behind the footer.

- Compare the starter Warehouse at 1280 × 720, 390 × 844 and 320 × 568. Keep the stage tracker on one row. Look at the labels inside buttons, including **Server 1 · Agenda** and **Archives · Upgrade** on a contact job.
- Resize through 640/641, 820/821 and 959/960 px. Look for clipping where the briefing, equipment and header switch layouts. At each width inspect the card, dismiss it, and check the same target stays selected.
- Check the first finale with four equipment choices, then the larger veteran pool, a long Corp plan, and a long pinned card name. Confirm the last card and the enter button are reachable without covering each other. Include the sideboard editor and debrief.

## Staged heist loadouts · December 1, 2026

All 1,533 tests passed, plus TypeScript, the 473-clip audit and production build. Tests exercise guided pin swaps, progression after a loss, abandonment, the unlock schedule across all three Runners, early contact loans and server validation. [Matched fresh careers](bench/heist-results.md#smaller-first-heists-edition-15) cover 432 heists at Security I.

Two isolated Chromium guests played from the Warehouse through Headquarters, one winning and the other flatlining. Both kept Swift at debrief, reloaded the Safehouse and entered the next raid with Deny. Equipping a pinned Makler showed the duplicate warning, which cleared when the guest changed the pin. The first Warehouse had three openers, the first finale had four equipment cards, and the next editor had eight candidates and two presets. A veteran guest still selected a city contact card, an alternate paid breaker and alternate free equipment. Checked desktop and 320- and 390-pixel widths, including the Safehouse at 1280 × 720. These checks used temporary databases and separate guest profiles.

## Breaker selection and city sideboards · December 1, 2026

All 1,531 tests, TypeScript, the 473-clip audit and the production build passed. The [matched breaker trials](bench/heist-results.md#breaker-choices-and-permanent-contacts-edition-15) cover 317 second-raid swaps and 562 finale swaps. Starter and alternative began with matching hands, stacks and equipment after accounting for the selected card. The shared pilot now avoids trashing its only program for an ice class when Spec Work offers no disposable program.

An isolated Chromium guest with five recruited contacts took Maintenance Access on the open route, pinned Curupira as a paid spare in the next raid and swapped Makler for Curupira with both free slots occupied. Headquarters then opened with Cat’s Cradle and DreamNet installed, Curupira in hand. Checked the 1280 × 720 Safehouse without vertical scroll, plus equipment and sideboard controls at desktop and 320- and 390-pixel widths. No guest or account data from the live game was used.

## Shared offline search · December 1, 2026

The current single-action search keeps six sampled worlds and the trained next-turn estimates. Across 720 paired repeat attempts per tier against a fixed regular Corp, the Runner won 630 versus 604 on I and 372 versus 315 on IV. On 360 deals per tier against a fixed regular Runner, searching Corp wins were 84 versus 55 on I and 249 versus 208 on IV. See [the paired comparisons and tradeoffs](bench/heist-proposals.md#first-actions-versus-multi-click-plans). Multi-click commitment, candidate ranking, longer rollouts and between-job search were retired. Live opponents and Heist difficulty settings are unchanged.

The early exit cut 17.2% of branches across 46 games and matched every action and the acting seat’s memory. All 1,528 tests, TypeScript, the campaign clip audit and the production build passed.

## Engine simulation for the Runner · December 1, 2026

In 360 matched heists per tier, searching up to four opening actions through the Corp reply improved planning clears from 290 to 299 at I and from 150 to 166 at IV. The base-tier interval includes zero. [Search notes](bench/heist-search.md) cover the comparison, frozen losses, alternate-future probes, latency, coverage and known reconstruction limits. This is an offline tool. The production Runner still uses the shared policy.

The full suite passed 1,521 tests including four search checks, TypeScript, the campaign clip audit and build. Normal matches produced the same outcome and reason on all 720 controls taken before the engine change. In 44 synthetic finales, all 8,049 acting-seat decisions and both final projections matched the previous engine. The rules fingerprint changes because the engine now accepts an analysis starting position. No existing saves were used.

## Shared Runner memory fix · December 1, 2026

The search probe exposed a proposed rig that required more memory than the Runner had. The planner now skips those hypothetical installs. Both previously stubborn Padma deals cleared on the original streams. The 63 frozen finales still had 43 wins, including two gains and two regressions. In the 24-future replay #188 improved from zero wins to 18 and #236 from zero to 12.

On a second fresh set, stock clears changed from 302 to 304 at I and from 169 to 168 at IV, each out of 360. Adding offline search to the corrected planner gave 319 and 169 respectively. All 1,522 tests, type checking, the voice audit and production build passed. Both sparring sets retained the same aggregate results on 576 matches per set. See [the full comparison](bench/heist-search.md#second-fresh-set).

## Revisiting the 18% of Security I losses · November 30, 2026

The previous 360 planning heists included 66 losses. I played 12 of those starts from the first decision of the losing job through Headquarters, retaining the original gear and any prior prep results. I won 11 on the first try. The last one took a retry with a better Boomerang mark and bioroid clicks. In three separate one-choice replays the original pilot cleared the entire heist after spending one last click clearing a tag or drawing instead of pressing on. The [hand notes and replay method](bench/heist-loss-replays.md) cover the individual hands, including two additional successful attempts on Jinteki deals where both pilots had consistently failed.

**Play versus chance.** For all 63 lost finales, keep the original prep, map, equipment and unperturbed opening. With the original Corp, the revised Runner cleared 42 of the 63 on the original stream. Changing only later random choices let the original Runner win 44.2% of the sampled futures. The revised Runner won 70.1% against that same Corp and 65.5% against the revised Corp. Changing decisions and changing luck both help on many of the same deals. The result gives no defensible fraction of losses that were unavoidable.

**Complete heists.** The 360 development deals (`night-stairs`) went from 294 to 306 clears. Forty-seven previous losses became wins and 35 previous wins became losses. All three original prep deaths were recovered, with no new prep deaths in these 360 deals. That is a check on the changes we selected with those examples. The independent comparison below starts each attempt from the beginning.

| Security and loadout | Original pilots | Revised Runner only | Both revised | Wins gained / lost vs original |
| --- | ---: | ---: | ---: | ---: |
| I, planning | 584/720 (81.1%) | 584/720 (81.1%) | 599/720 (83.2%) | 79 / 64 |
| I, fixed | 475/720 (66.0%) | 512/720 (71.1%) | 527/720 (73.2%) | 133 / 81 |
| IV, planning | 263/720 (36.5%) | 312/720 (43.3%) | 307/720 (42.6%) | 125 / 81 |
| IV, fixed | 195/720 (27.1%) | 210/720 (29.2%) | 203/720 (28.2%) | 83 / 75 |

The full comparison uses `dawn-commute`, 60 matched heists for each of 12 Runner/Corp pairs at each tier. The two strategies share the route, pilots and prep. Planning uses the reports for final equipment, fixed ignores them. Approximate 95% paired intervals on the planning change are +2.1 ±3.3 points at I and +6.1 ±3.9 at IV. At I the planning edge over fixed fell from 15.1 to 10.0 points. At IV it rose from 9.4 to 14.4 points. At I, Zahya cleared 209/240, Padma 210/240 and Esâ 180/240. At IV the figures were 108, 94 and 105. The full heist estimates do not establish near-perfect expert play. Esâ on I remains the clearest gap between the three pilots. No starting funds, ice, score goals, clocks or heist rules changed.

To reproduce from `game/`, run `node --experimental-strip-types heist/campaignBench.ts --ladder dawn-commute 720` and select levels 1 and 4 with strategies `plan` and `fixed`. Use the same command on `4d23aac`, then on the mixed pilot directory described in the hand notes. Compare on the tuple of level, strategy and seed index. The [sparring pass](SPARRING.md#paired-pilot-and-deck-check) separates the Runner, Corp and deck changes and checks all three difficulties. Code paths are shared with Skirmish for regular match decisions, with extra policy only for raid objectives and active heist systems.

**Verification.** TypeScript, the 473 campaign voice clips, all 1,517 tests and the production build passed. The first parallel suite hit an EPIPE in the public guest server test. Both subsequent full runs with three workers passed, including the final lists. The local WebSocket hello matched edition 15, the built browser hash and the same rules fingerprint (`2-c473f9978311859e`). Replayed both old policy timeouts using the archived comparison flag, and checked the small-sample reproduction commands for heists and sparring.

## Mulligan diagnosis and the Security ladder · November 30, 2026

**What went wrong.** On the original 300 introductory deals the pilot redrew 84 times. Eight losses became wins, ten wins became losses and 66 outcomes stayed the same. The other 216 hands were kept either way. With random draws from a shuffled deck, always keeping and always redrawing have the same expected opening distribution. Any edge has to come from identifying the hands worth replacing. A single lucky replacement does not establish that a particular keep was a mistake.

The match pilot often spent Mutual Favor before Archives to get a killer for a sentry it could pass. On `sq-diagnosis/101` Esâ spent two clicks fetching and installing Boi-tatá against NBN. She had no fracter for HQ, spent ten clicks taking basic credits, and lost to the agenda race. Even after fixing that timing, an unrelated visible sentry could outscore the route when picking the breaker. On `sq-diagnosis/442`, the prompt advised targeting a fracter, then chose Orca instead. The revised pilot saves the tutor where the probe is affordable, prioritizes the required breaker in the search, and continues to fund or look for it beyond turn one. Against Jinteki, taking damage remains a reason to seek a killer.

**Separating selection and play.** On 2,400 independent Warehouse seeds, both keep and redraw were played from the same original hand. Each pilot picked its policy from its seat’s view before either result. The table fixes the game rules to edition 14 (`206b04d`). For each row the two columns select outcomes from the same pair of trajectories using the old or new opening decision. The Corp pilot and route are fixed. The hand is matched even though a redraw consumes shuffle randomness and later random events can diverge.

| In-game Runner pilot | Old selection | New selection |
|---|---:|---:|
| Original | 87.25% | 87.38% |
| Revised | 95.54% | 95.42% |

On the 516 deals containing Mutual Favor in the initial three, keeping won 80.8% with the old match pilot and 95.9% with the new one. The fraction that finished with the prize rose from 47.1% to 76.7%. This is the clearest explanation for the apparent weakness of tutor hands. The improvement to the in-game pilot also lets it recover more poor deals, so a mulligan has less room to rescue a win.

**Shipped rules, fresh deals.** Run `node --experimental-strip-types heist/gripBench.ts --paired underpass-eval 2400`. Intro uses Docklands Pass and Tailgate. Later uses the first offered site, with a drawn signature. Relay includes only maps offering it and overlaps the later cohort. These are first raids at Security I. No AI choice sees the opponent’s hidden cards, the replacement draw or the future. Prize counts require a win.

| First raid | Keeps only | Always redraw | Selective | Redraws | Wins gained / lost vs keep | Prizes gained / lost |
|---|---:|---:|---:|---:|---:|---:|
| Intro Warehouse | 2301/2400 | 2280/2400 | 2310/2400 | 364 | 15 / 6 | 44 / 26 |
| Later, map order | 2098/2400 | 2066/2400 | 2109/2400 | 475 | 38 / 27 | 55 / 54 |
| Relay first | 1327/1782 | 1321/1782 | 1341/1782 | 359 | 39 / 25 | 31 / 9 |

Overall gains versus forced keep were +0.38 ± 0.37, +0.46 ± 0.66 and +0.79 ± 0.88 percentage points respectively (approximate 95% paired intervals, using the sample standard deviation of per-seed win differences). There is no evidence for a large win lift from the decision alone. Among the 364 hands the Warehouse pilot actually replaced, it gained 2.47 points of raid wins, 4.95 points of prize wins and finished 0.61 turns earlier on average. The paired benchmark does not choose the better outcome after seeing both.

On 800 Warehouse starts per Runner, Zahya redrew 10.5% and won 96.1%, Esâ redrew 19.4% and won 96.4%, and Padma redrew 15.6% and won 96.3%. In the separate `support` and `fracter` arms a spare fracter occupies one of the six flexible slots in both decks. Switching the pin from Tailgate to the fracter changed wins from 96.6% to 96.3% and prizes from 64.0% to 72.4%. A fracter still has value when detouring. It is no longer the only predictable answer to HQ. The commitment to a pin comes before the identity reveal. The mulligan comes after it.

**Security.** Run `node --experimental-strip-types heist/campaignBench.ts --ladder night-stairs 360`. Each level includes the same 360 whole heists (30 per Runner/Corp pair). A prep flatline counts as a loss. The planning pilot chooses a public route, plays hard and uses actual reports for its finale loadout. Fixed plays equally hard on the same route and uses the same blind loadout every time. Medium uses adaptive planning with a medium player for all three jobs. Practiced chooses a precommitted signature per Runner before the Corp draw, then plans normally. Those choices came from 180 separate `sig-edge` deals across all eight kits. Changing the starter can displace duplicate loot. They were Docklands Pass for Zahya and Padma, Swift for Esâ.

| Security | Old planning | Planning | Fixed | Medium | Practiced |
|---|---:|---:|---:|---:|---:|
| I | 61.4% | 81.7% | 64.2% | 65.8% | 80.8% |
| II | 53.1% | 65.0% | 44.2% | 44.2% | 60.6% |
| III | 51.1% | 51.9% | 35.6% | 37.5% | 50.3% |
| IV | 41.1% | 42.5% | 25.0% | 30.3% | 38.3% |

The planning pilot at I cleared 83.3%, 80.8% and 80.8% as Zahya, Esâ and Padma respectively. At IV those rates were 43.3%, 42.5% and 41.7%. These are pilot results. The goal is near-consistent wins for expert players at I and a real challenge at IV. No human skill tier is calibrated to these bots. An 82% planning clear rate alone does not show experts clear almost every time.

**Tuning choices.** In the 216-deal `spiral-sec` trial with no Security I theft reinforcements, three Corp starting credits yielded 81.5% planning wins versus 67.1% fixed. At one credit, planning reached 86.6% but fixed rose to 80.1%. Three preserved more reward for responding to intel. Also tried paying 3 or 6 extra Runner credits per stolen system with the Corp at 5 credits. The larger payout reached 81.0% but added another exception and weakened the reason to skip a detour. Edition 15 uses 3/8/11/11 Corp credits at Headquarters. Theft adds a central guard only at II. On the clock, Relay receives 9 credits and still has three turns. Warehouse gets 5 and announces its opening HQ class after entry. Later ice remains hidden. Historic rules remain available for ongoing heists.

**By hand.** Zahya (`tram-side`, HB) redrew a killer and fracter looking for a decoder. Tread Lightly let her finish on turn one without the prize. Esâ (`manual-3`, Weyland) kept Clean Getaway and VRcation, paid for Cleaver and finished on turn two without the prize. Padma (`switch-3`, Jinteki) redrew into two VRcations, took Karunā’s four damage, and used Tread Lightly to take Switchboard. She was one credit short of breaking Palisade and finished on turn three. At the Lab, a pinned Unity and Sure Gamble let her take Index and both R&D breaches. At Headquarters she equipped Orca and Cacophony against the scouted sentry-heavy Clinic. Two early HQ attacks got her to five points, then barriers on R&D and a scoring remote held her there. She sacrificed memory-intensive gear for Mayfly and Devadatta Drone, lined up three accesses at R&D with Index and won 7–2 on turn seven. This was one hand-directed clear against the Corp pilot.

**Reproduction and checks.** For the old comparison use an isolated copy of `206b04d` with the current two benchmark files. For the edition 14 AI-only comparison also copy the current `ai/decks.ts`, `ai/runner/heist.ts` and `heist/plans.ts` (the public guard helper returns the original classes on edition 14). Join the two paired CSVs by route and seed index to apply either recommendation to the same trajectories. The paired harness is for first raids. The full-heist numbers also include later openings and Headquarters.

TypeScript, 473 campaign clips, all 1,505 Node tests and the production build passed. Chromium verified the class clue, changing the pin, keeping, redrawing and reloading before and after the choice. Checked the opening board at 1280 × 720, 390 × 844, 320 × 568 and 844 × 390. Rules fingerprint `2-c473f9978311859e`. The restarted local server matched the new rules and browser build.

## Two guaranteed cards and a mulligan · November 30, 2026

Edition 14 deals the signature, the pin and three random cards on every job. The old script supplied breakers and income to keep short raids moving. It also removed the decision to keep a solvent hand or dig for an answer. Now one paid breaker can take a sideboard slot and the pin from job one. Relay uses this same slot. The other three go back into the deck on a redraw, so a card can return. Loot, contact breakers and Boomerang draw normally.

**Played by hand.** I chose each Runner action against the Corp pilot on the same introductory Warehouse deal, `signal-dawn` (Jinteki, Docklands Pass, Tailgate).

- **Zahya** redrew two Sure Gambles and Daily Casts looking for a breaker. Daily Casts returned alongside another Tailgate and DZMZ Optimizer. Two VRcations later, she took HQ on turn five and missed Switchboard. Replaying with Makler pinned instead, she kept her cash, installed Makler before taking four net damage from Karunā and finished on turn two with Switchboard. This changed the deck and used knowledge of the first play.
- **Esâ** kept Cleaver and two Sure Gambles. Finding Boi-tatá let her pay to break Karunā twice and finish on turn three with Switchboard. At the Lab she pinned Buzzsaw and redrew a hand containing her new Swift. Swift went back in the deck, while Switchboard stayed installed. Paying N-Pot directly let her finish in two turns.
- **Padma** redrew Tread Lightly, Sure Gamble and Daily Casts for Mutual Favor, Clean Getaway and Verbal Plasticity. She fetched Orca, then had to spend clicks on credits to cover its 10-credit install and Karunā. She took HQ on turn four and missed Switchboard. In a separate NBN Relay (`layover`), accepting tags instead of assembling a rig won Express and both central breaches on turn one.

**First-raid experiment.** Run `node --experimental-strip-types heist/gripBench.ts grip-validation 300`. Each of 300 introductory and 300 later starts plays two pin choices and three mulligan policies (pilot, always keep, always redraw), for 3,600 raids. Security I, 25 starts per Runner/Corp pair per route. The Warehouse comparison replaces one Tailgate in the sideboard with a pinned fracter, so it measures both the deck swap and the guarantee. Prizes count only on a win. The table shows 100 introductory starts per Runner using the pilot’s mulligan policy.

| Runner | Redraws with Tailgate | Wins / with prize | Breaker pin | Wins / with prize |
|---|---:|---:|---|---:|
| Zahya | 24 | 90 / 57 | Makler | 91 / 63 |
| Esâ | 30 | 89 / 58 | Cleaver | 92 / 70 |
| Padma | 30 | 84 / 60 | Pressure Spike | 92 / 79 |

With Tailgate the pilot redrew 84/300 hands. Hands with a fracter or Mutual Favor rose from 110 to 143. Always keeping won 265 raids (171 prizes), the pilot won 263 (175 prizes), and always redrawing won 257 (166 prizes). No clear win advantage for selective redraws here. Pinning a fracter brought basic draw clicks from 2.18 to 1.39 per raid, with 275 wins and 212 prizes. The bigger decision was what to pin. The pilot keeps strong income and draw hands even when they lack a breaker.

**Complete heists.** Run `node --experimental-strip-types heist/campaignBench.ts --openings grip-validation 300` on this revision and on `896bf8e`. Same seats and seeds, same introductory route (Warehouse, Lab, Headquarters) and later sites in deal order. A changed deck or mulligan changes subsequent draws. The comparisons include other opening and pilot adjustments and describe scripted play, not human win probabilities.

| Measure | Scripted opening | Signature, pin and draw |
|---|---:|---:|
| First Warehouse wins | 269/300 | 263/300 |
| First Warehouse wins with prize | 172/300 | 175/300 |
| Mean first Warehouse turns | 3.6 | 3.2 |
| Introductory heists won | 182/300 | 170/300 |
| Later heists won | 174/300 | 153/300 |
| Relay first, raid wins | 53/70 | 48/70 |
| Relay first, wins with prize | 23/70 | 13/70 |

Relay remains the tightest start. In a separate tuning sample (`grip-probe`), dropping the former Relay breaker without changing the pin policy won 21/40 first Relays. Using the regular pin and revised keep policy brought that to 29/40. No extra guaranteed card or turn was added.

**Checks.** Tests cover all three Runners, random draws, retaining exact card copies, deck conservation, one free decision, server resume and the finale. Chromium covered the briefing, changing the pin, keep, redraw and reloading before and after the choice. Checked 1280 × 720, 390 × 844, 320 × 568 and 844 × 390. TypeScript, 473 campaign clips, 1,502 Node tests and the production build passed. The local server reported edition 14, rules fingerprint `2-96f0811d05715cd0` and the matching browser build.

## Paid raid openings and a single-screen Safehouse · November 30, 2026

New attempts use Heist edition 13. The first two raids start without installed breakers. The ordinary prize is still a visible 4/1 agenda behind one facedown ice. The normal approach window determines whether the Corp spends the credits to rez. Regression tests cover each Runner paying a click and the printed cost, the Corp's paid rez and the Runner projection on both sides of that window. Cross-faction deals exercise all three possible guards for the Warehouse, Lab and Relay and check that the original Corp deck is unchanged. Urgent Audit still opens with two advancements. The edition 12 deal is retained for ongoing games and replays.

**Matched play.** Run `node --experimental-strip-types heist/campaignBench.ts --openings roof-trial 240` from the game directory. Each seed plays an introductory route (Warehouse, Lab, Headquarters) and a later route (first two sites in deal order), at Security I. The sample balances 3 Runners × 4 Corps with 20 seeds each. Each seat uses projected information. The finale equips using earned reports. Bonus counts require a job win. Whole-heist wins count every start, including early flatlines. The old benchmark used commit `2957578` with the same harness and seeds.

| Measure | Previous opening | Paid opening |
|---|---:|---:|
| First Warehouse wins | 240/240 | 217/240 |
| First Warehouse wins with prize | 240/240 | 147/240 |
| Mean first Warehouse turns | 1.5 | 3.4 |
| Introductory heists won | 145/240 | 146/240 |
| Later heists won | 140/240 | 134/240 |
| Relay first, raid wins | 60/63 | 50/63 |
| Relay first, wins with prize | 9/63 | 22/63 |

The first paid prototype kept two turns for Relay and won only 44/63 first Relays. Three turns plus more cash when Sure Gamble is crowded out brought that to 54/63. Once the pilot also used the new third turn to time detours, it secured more prizes and finished fewer Relays. A separate Warehouse pilot adjustment delays Orca against non-Jinteki Corps when the Archives guard is unknown. Across 80 Shaper Warehouse starts this raised raid wins from 62 to 71 and prizes from 20 to 59. Whole-heist wins moved from 50 to 46. The pilot still overvalues some detours. These comparisons measure a scripted pilot and repeated deals. They do not estimate first-time human win rates.

**By hand.** In `rainy-platform`, Zahya paid for Carmen and broke Karunā. The optional run exposed N-Pot. Jinteki scored Switchboard while Zahya saved for Makler. HQ still yielded Swift on turn three. In `canal-road`, Padma spent ten credits on Orca against Weyland, took until turn four to get through Maskirovka and missed Switchboard. Replaying that deal, a blind Archives run let Flywheel pay the Corp. Mutual Favor then installed Pressure Spike and a turn-one run stole Switchboard. HQ ended the job on turn two. The second line illustrates a possible trade on a known deal.

**Layout and entry.** Chromium covered fresh, in-progress and fully recruited guest profiles at 16 sizes from 320 × 568 to 1440 × 900, including phone landscape and breakpoint edges. All 48 combinations fit without document scrolling, clipped controls or overlapping pins. Checked each district, opening and dismissing dialogs, planning with an unlocked signature, borrowing on an open route, entry to Warehouse, resume and abandon. Inspected the initial Runner projection in the actual guest session. The browser saw the public prize, no guard title and no installed breaker. TypeScript, 473 campaign clip checks, 1,501 Node tests and production build passed. Rules fingerprint `2-9ccd93c2fce8c2fb`.

## Tighter stacks and individual ice slots · November 30, 2026

In Chromium at 1440 × 900, three Telework Contracts took 202 pixels across the rig (previously 228). Three grouped Regolith Mining License cards took 184 pixels across the roots (previously 211). At 390 × 844 the three Contracts took 151 pixels (previously 161). At the tested phone sizes every exposed copy kept at least 45 pixels of width. Cards with two counters had at least 51 pixels. Number and token taps targeted the corresponding copy. The 720 sampled counters stayed visible with a neighboring copy raised.

Checked both seats from 320 × 568 to 1440 × 900 in disposable Chromium, including 144 interaction cases and 66 with reduced motion. Phone tests emulated touch. Covered drag, hover, keyboard focus, activation, runs, direct ice placement, root upgrades, optional trash and splitting a remote from its neighbors. A rapid tap from Palisade in hand to the destination counter on a 320-pixel phone now installs on the intended server. Double tapping a Regolith or Telework still pays out once. During join and split animations, none of 1,845 sampled card locations were hidden by their server frame.

TypeScript, 473 voice clip checks, the production build and all 1,500 Node tests passed. The rules fingerprint is unchanged.

## Lifting duplicate cards · November 30, 2026

In disposable Chromium, checked both seats at six sizes from 320 × 568 through 1440 × 900. Hover and keyboard focus brought each copy to the front without moving the next hit target. Walked rapid pointer crossings, installed cards into grouped remotes, checked runs and traced the motion when adding and retiring a copy. Reduced motion settled immediately. Phone layouts used emulated touch.

Played Telework Contract and Regolith Mining License from the middle of three copies. The visible strip and front card used the same action font and height. The full label fit on the raised card and in the hold preview. Each activation took three credits from the selected copy only. In landscape, a tap closing the preview near the next card could swallow its activation as a double tap. Moving the close control down let a quick follow-up tap play the card, while a true double tap still sent one action.

TypeScript, 473 campaign clip checks, the production build and 1,500 Node tests passed. The rules fingerprint remains `2-a9c9cb2be0952c68`.

## Duplicate stacks · November 30, 2026

Rules fingerprint `2-a9c9cb2be0952c68`. TypeScript, 473 voice clips, the production build and 1,500 Node tests passed. The build checked 645 cards and 864 rulings (859 tested, five recorded exceptions). Projection tests cover grouping across intervening servers, both perspectives, individually addressable counters, and splitting when new ice or a second root arrives. Hidden cards, hosts, different faces and objective targets remain separate. Copy numbers align with payment choices and trigger order even when a subset is offered.

In disposable Chromium, used rig fixtures from 320 to 1,440 pixels wide. Inspected and activated individual copies, dragged Conduit to R&D, selected a later duplicate in a trigger order and trashed a middle copy. Ran 48 remote targeting cases and 30 additional drag cases, including both seats, keyboard runs, access, optional trash, new remote, cancelled drops and holding a drag near the top of a landscape phone. Desktop zoom was approximated by resizing the viewport. Phone tests emulate touch in Chromium.

Sampled joins and splits in both seats at 1,440 × 900, 390 × 844 and 568 × 320. The largest initial change in a tracked server edge or root card position was 1.1 CSS pixels after correcting the scale origin and the cold font load. Counted 23–25 distinct server positions per glide in this run. On the rig, a second Daily Casts flew in, its first payout left other cards stationary, and the exhausted copy fragmented into the heap. With reduced motion, each transition used one settled position. Timing measurements describe these fixtures on this machine.

## Heist refits and city outposts · November 30, 2026

[Playtest results](bench/heist-refit.md) cover hand-directed openings, 1,152 paired heist maps, 768 loan comparisons and 48 careers. The second raid now supports a paid spare in one of six slots. Five districts have persistent, Runner-specific progress and a cross-route loan at two distinct Runners.

Checked the new artwork and district targets on desktop and at 320 pixels wide in disposable Chromium. A saved guest picked the Courier's outpost, took the Dockworker's Relay contract, swapped one card, loaded a full loan preset and entered with Virtuoso. A fresh guest played Warehouse and Lab, packed Sang Kancil for Headquarters, reloaded and paid to install it. TypeScript, 473 voice clips, production build and 1,496 Node tests passed.

## Heist system balance · November 30, 2026

Edition 12, rules fingerprint `2-73b34d8a172969ae`. [System playtests](bench/heist-systems.md) records the three hand-played situations, the prototype comparisons and the final per-card table. Reproduced all 6,528 final comparison games byte for byte and matched the outcomes of 384 complete routes and 384 fresh attempts using the checked-in benchmark. The sample covers all 12 Runner/Corp combinations at I and III. Fresh attempts use I.

TypeScript, 473 voice clips, the production build and all 1,493 Node tests passed. Tests cover threat-aware N-Pot passage, a live Warehouse prize run, central rewards stacking with Express, and Perimeter on open, single-ice and multi-ice remotes. Chromium checked the bounds and art on all 32 scenario faces. The local server returned the new rules and manifest fingerprint and served the revised card text.

## Heist card frames · November 30, 2026

Compared the previous frame, a dark full-bleed draft and a light foil draft at table size and next to Offworld Office, AMAZE Amusements and Docklands Pass. Kept the light frame because the full-bleed crop obscured the subject in several illustrations. Verified every rendered face in Chromium, including the text bounds, cost and trash badge clearances and the longest Ghost Probe rewards. Checked the live Warehouse agenda, the score area, the hardware in Test lab and the Corp upgrade in Headquarters. Tapping the inspect control at 320 × 568 opened the correct card without obscuring the title. TypeScript, the production build, 473 campaign clips and all 1,491 Node tests passed. Only artwork and UI placement changed. The rules fingerprint remains `2-dad2388a3947cc54`.

## Heist Safehouse and playable systems · November 30, 2026

Edition 12 rules fingerprint `2-dad2388a3947cc54`. TypeScript, 473 campaign clips, the production build, all 1,491 Node tests and 241 focused Bun tests passed. Scenario cards resolve through ordinary agenda, upgrade and hardware actions. Tests cover the Corp scoring a system, recovery from Archives, Runner vs Corp trashing a contract, declining that trash, removal of hardware, derezzing and temporary root blanking. The new guard fixtures cover all four Corps, contact exceptions and the boundary between public guards and hidden finale intel.

In Chromium, a temporary guest entered Warehouse, inspected the faceup agenda and reloaded the game. One playthrough stole Switchboard and found the hardware installed in Test lab. The other completed both jobs for cash, then ran HQ at Headquarters, accessed Salvage and paid 3 credits to trash it. The effect left the tracker. Each flow ended with a concession and banking Swift. Reloading the Safehouse showed 2/8 kits. A separate 8/8 fixture inspected records, entered a raid, cancelled an abandon and then abandoned it. Tested desktop and 320-pixel mobile widths. No page errors in the completed runs.

All 32 rendered faces decoded with artwork in Chromium. Measured the text bounding boxes for paper-panel overflow and trash badge collisions, including the Ghost Probe agenda and contract. Inspected all eight paintings and verified the illustrated cards on the actual board. The lightweight deployment catalog staging step packaged 1,240 normal images using only its declared inputs. The eight scenario paintings are separate runtime assets. The full Docker release image was not built.

The original Runner pilot went straight for the job in every ordinary Warehouse, Lab and Relay opening across 48 seeds per job at Security I. Evidence was the exception because the system agenda itself counts as evidence. These autopilot games cannot measure the value of targeting an agenda. The Corp uses its usual scoring, installation, rez and run decisions.

For a paired comparison, run `node --experimental-strip-types heist/raidBench.ts routes physical-01 24` at the default Security III. Each of 24 seeds has six ordered pairs of raids. Each order is played through Headquarters with four opening policies. When the pilot selects a basic run and both targets are legal, change that first run to the primary objective or to the public target. Initial economy, run-event openings, subsequent choices and the Corp pilot stay the same. The CSV records the actual first server, including where no fork was possible.

| First raid opening | Second raid opening | Secured targets across both raids | Lost raids | Heists won / 144 |
|---|---|---:|---:|---:|
| Job | Job | 48 | 18 | 60 |
| Job | Target | 79 | 37 | 62 |
| Target | Job | 73 | 32 | 64 |
| Target | Target | 110 | 48 | 68 |

Target-first in both raids flipped 22 losses to wins and 14 wins to losses against job-first. It helped more with Relay first (21 vs 14 heist wins) than with Lab first (15 vs 16). An opening changes subsequent board states, cash, intel and Corp upgrades as well as hardware. These are paired pilot outcomes on repeated maps, not an isolated hardware effect or a human win-rate estimate. The manual checks cover natural steals and trashes, including paying full trash cost from a regular HQ access.

## Shared dropdowns · November 30, 2026

All 12 in-game dropdowns use the shared Select control. TypeScript, 473 campaign clips, the production build and all 1,487 Node tests passed.

An isolated Chromium guest exercised Security, the starting card, paid ability windows, workshop filters and sorting, and replay speed. Checked keyboard selection, typeahead, Tab, disabled options, Escape inside a dialog, and touch selection at 320 × 568. A 63-option fixture kept the closed field on one line, showed the full name in the menu and scrolled to the final option. Verified reduced motion and forced-colors mode in Chromium. The native picker fallback was simulated by disabling the CSS feature query. No other browser engines were tested.

## Draw the Corp on entry · November 30, 2026

Edition 11 rules fingerprint `2-efc63b209660e870`. All 1,487 Node tests and 237 focused Bun tests passed. TypeScript, 473 campaign clips and the production build passed. Server tests reject a named Corp at launch or between jobs, preserve the faction through the finale, and record the right matchup. Seeded draws reached every eligible faction with and without a prior opponent.

An isolated Chromium guest chose Padma, entered the Warehouse and saw the Corp in the objective strip at 320 pixels. Reload and resume kept that Corp. Four restarts drew a different faction from the preceding run. The final Warehouse revealed Skunkworks at HQ and carried that intel and HB into the Lab. Planning and first-raid screens also fit at 1,280 pixels.

`node --experimental-strip-types heist/learningBench.ts early corp-reveal 8` ran eight first/second-heist pairs with five policies per deal. The 16 draws were Jinteki 5, Weyland 5, HB 4 and NBN 2. All eight pairs changed opponents. The strategic pilot won 9/16. This small simulated sample checks the draw and progression, and does not estimate human difficulty.

## Abandon and retry · November 30, 2026

Edition 11 rules fingerprint `2-5ba565ac8f58c74b`. All 1,485 Node tests passed with isolated PostgreSQL schemas. All 235 focused Bun tests passed for Heist, AI and server-side heist actions. TypeScript, 473 campaign clips and the production build passed.

An isolated Chromium guest canceled an abandonment, then restarted from a live job, the route choice, equipment selection and Headquarters. Reload returned to the replacement Warehouse at stage 1. The archived result led to planning without a reward. Conceding the Lab and banking Swift unlocked the second signature. Abandoning the next heist left Swift and heist 02 intact. Checked desktop and 320-pixel planning and confirmation screens. Server tests covered ownership, stale tabs, clock skew, the unbankable result and replay preservation between jobs.

Replaying six edition 11 heists with recorded Runner moves and the current Corp policy reproduced all six original final scores and outcomes. Older editions no longer have a separate opponent policy.

## Clinic and shared Corp decisions · November 30, 2026

Edition 11 rules fingerprint `2-53e1e7f607ce6f36`. All 1,483 Node tests passed using the existing local PostgreSQL service with isolated schemas. All 239 focused Bun tests passed. TypeScript, 473 campaign clips and the production build passed. Checked 42 saved jobs from editions 8–10 against their original builds. Both seat projections matched for all 6,482 frames and the Corp made the same 1,105 choices.

An isolated Chromium guest entered Warehouse, inspected the board and resumed a push after a reload, lost the bonus, then took the safe exit at the Lab. The equipment screen led into Headquarters with a seven-point goal and no turn timer. Reload preserved edition 11. At widths of 320 and 1,280 pixels the page stayed within the viewport. No page errors occurred.

[Clinic playtests](bench/heist-clinic.md) covers the 12 manual heists and the paired AI comparisons.

## Selective heist deadlines · November 30, 2026

Edition 10 rules fingerprint `2-c5ab3382121bedcb`. All 1,478 Node tests passed with isolated PostgreSQL schemas. All 234 focused Bun tests passed for heists, AI, server admission and replay files. TypeScript, 473 voice clips and the production build passed. Rulings covered 859 of 864 with five documented exceptions.

[Timing and pressure](bench/heist-pressure.md) covers two manually played kit scenarios, two continued finales, 144 paired stall checks, 480 fresh stall checks and 48 isolated finales. Against commit `f7adc09`, 12 edition 9 jobs had identical opening deals, 1,450 projected seat views and 250 Corp decisions.

At 320 × 568 and 1280 × 802, Chromium checked the first briefing, board, push offer and equipment. The compact board kept its objective on one line. Checked inspecting the board from an offer, starting a push, reloading on its final turn, failing the push, keeping intel and reaching a finale with two seven-point goals and no countdown. A separate pass completed a successful push. Scripted UI checks used disposable guests and temporary schemas.

## Fresh heists and lockdown · November 30, 2026

Edition 9 rules fingerprint `2-ffc6ac1534defbfc`. All 1,474 Node tests passed using isolated PostgreSQL schemas. All 225 focused heist, AI and server admission tests passed under Bun. TypeScript, 473 voice clips and the production build passed. The build covered 859 of 864 rulings, with five documented exceptions.

[Fresh starts](bench/heist-fresh-starts.md) records 22 manual heists across 12 collections, including 10 second attempts. Default Zahya versus Jinteki at Security I throughout. Only the Corp used the automated pilot. The final two paired careers split their results in opposite orders. No player saves were used. Compared 12 edition 8 boards with commit `ba5d13c`. Starting deals, 2,098 projected frames across both seats and 326 Corp decisions matched.

Chromium checked Warehouse and Test Lab, exit inspection and returning to the same choice, equipment, Boomerang in the opening hand, and reloading the finale at 1280 × 802 and 320 × 568. The revised first exit fits the narrow viewport without scrolling. In a separate UI-only test, advancing through the clock verified the final-turn warning, loss at turn nine, banking Swift and seeing Express on attempt two. That scripted timer check is excluded from the playthrough results. Servers used temporary schemas and fresh guest profiles.

## Reading the board · November 30, 2026

Edition 8 rules fingerprint `2-e5e67e8df819dbb1`. All 1,468 Node tests passed, including isolated PostgreSQL server tests. Bun passed 219 focused AI, heist and admission tests. TypeScript, 473 voice clips and the production build passed. Ruling coverage was 859 of 864 with five documented exceptions.

[Manual trials](bench/heist-results.md) used the Runner’s projected view against the Corp bot. They include first-heist losses and alternatives, three Audit matchups and loan sequencing. No new automated Runner win-rate sweep. Five edition 7 decision sequences were replayed against commit `f8b9aeb` and current code. All deals and 335 acting-seat frames agreed after excluding the new optional project advancement summary. In each of the 57 frames with a summary the value matched the visible card. These are synthetic saves, with four branches from the same Audit opening and one Headquarters board.

In fresh guest profiles, Chromium checked quiet and urgent Audits at 1280 × 802 and 320 × 568, including guard visibility, no unearned scout reports, live counters and reloading both boards. The urgent Enter label was added after the phone check showed the map preview below the fold. At 1280 × 800 and 320 × 568, the five contact presets could be loaded, applied and reopened. An invited Journalist entered with Overclock, which survived reload. Synthetic result and equipment screens checked the Retaliation lesson, uncovered breaker warning and Journalist finale opener. Test servers used temporary schemas. The local game’s hello handshake matched edition 8, the rules fingerprint and the built browser manifest.

## Safehouse, contracts and learning · November 30, 2026

Edition 7 rules fingerprint `2-b8367edf5606f271`. All 1,462 Node tests passed, including server checks with temporary PostgreSQL schemas. Bun passed 213 AI, heist and heist admission tests. TypeScript, the 473-clip voice check and the production build passed. The build verified 859 of 864 rulings with five documented exceptions.

Played 48 edition 6 heists with the original pilot and engine at commit `683410b`. The new engine produced identical setup/deck data and all 12,849 projected acting-seat decision and final views, covering 144 boards. Replayed 167 projected frames containing Ghost Probe state. No original player saves were used.

Isolated Chromium tested the guided Warehouse through a fresh next heist on a 320 × 568 touch viewport with reduced motion, including exit review, a hint, changing the opener and resuming a board. An advanced guest fixture opened Safehouse, invited the Dockworker, put Pennyshaver in the sideboard and opened with it at Relay, then reloaded the board. Another guest published the Audit trail, conceded the second job, banked the result and could add Solidarity Badge on the next heist after a reload. All UI data used temporary test schemas and fresh profiles. The live local handshake and browser manifest agree on edition 7 and the rules fingerprint. See [matched trials](bench/heist-results.md) for AI results and limitations.

## Heist raids, systems and commanders · November 30, 2026

Rules fingerprint `2-54e5a74fba01ecf9`. All 1,445 Node tests passed, including server tests in temporary PostgreSQL schemas. All 196 focused AI, heist and admission tests passed under Bun. An earlier run got a broken pipe on guest sign-in. That test passed in isolation and in two subsequent full runs. TypeScript, the 473-clip voice check and the production build passed. The build covered 859 of 864 rulings with five documented exceptions.

Reconstructed 33,373 saved frames across 120 simulated attempts at III and IV, including 238 raids and 118 finales. The complete frames matched at every step, across all 12 matchups at both levels, all nine plans and all seven systems on both sides. The [server tests](tests/server/heist.test.ts) cover disallowed routes, carried cards, scouting privacy, the final reveal and ending an incompatible older heist without erasing its history.

Headless Chromium played the default Warehouse and Lab, changed the card guaranteed in hand, and reloaded an active board and the next briefing. Separate runs as Padma against Haas-Bioroid exercised the Relay loan, Evidence room, custom cards, safe exits, thefts, timeouts, equipment, the debrief and continued play after all unlocks. The browser drove menu choices and the engine pilot played board moves.

Touch runs at 320 × 568 and 720 × 400 with reduced motion reached the next heist. Checked reward inspection, live countdown text and a suggested pickup on the next map. At the risk prompt, inspecting the board, reopening the offer and toggling the hint left the revision unchanged. The sampled offers fit without scrolling after shortening the text and adjusting the phone layout. The local server and browser serve edition 6. See the [balance trials](bench/heist-results.md) for their scope and limits.

## Heist roster, scouting and sideboards · November 29, 2026

Rules fingerprint `2-bc5fe3ad4294346d`. All 1,400 Node tests passed with isolated PostgreSQL schemas. The 23 heist and server admission tests also passed under Bun. TypeScript, the 473-clip voice check and the production build passed. Ruling coverage remained at 859 of 864 with five documented exceptions.

Chromium played Padma against Haas-Bioroid at I and Jinteki at III through all three jobs, using the local test server. It changed the sideboard before each job, checked the pinned card and starting counters, reloaded the Warehouse and saved an unlock. One scripted replay of the Warehouse timed out waiting for the next board decision. Subsequent runs completed. A returning guest won against Retaliation with Archives guarded, resumed with Padma selected after reload and saw both the imported Zahya record and the new Security III record. Mocked sessions covered edition 3 and 4 choices and layout at five widths including a 320-pixel phone and landscape.

[Paired self-play](bench/heist-results.md) covers all 12 matchups, damage and tag defenses, and deck adaptation on held-out Jinteki deals. The [Corp tests](tests/heist/corp.test.ts) check all 27 combinations of strategy and ice, including limited reports, guard placement and the older edition deals.

## Heist matchup tuning · November 29, 2026

Rules fingerprint `2-a9a244683419dfe2`. All 1,393 tests passed. The 19 heist setup, rules and collection tests also passed under Bun. TypeScript, the 473-clip voice check and the production build passed. Ruling coverage remained at 859 of 864 with five documented exceptions.

A fresh guest in Chromium played all three jobs against the local test server, equipped Cleaver and Cacophony, then saved an unlock and reloaded. Simulated connections also verified Azimat on earlier heists and equipment inspection and switching at nine widths. [Paired self-play](bench/heist-results.md) isolates the effect of a specialist card within each matchup and the value of using both reports.

## Corp plans and equipment · November 29, 2026

Rules fingerprint `2-da289abdd2309c3c`. All 1,391 tests passed with isolated PostgreSQL schemas. The 18 heist model, setup and rules tests also passed under Bun. TypeScript, the 473-clip voice check and the production build passed. The build covered 859 of 864 rulings with five documented exceptions.

In Chromium, fresh and migrated guests each played a full route on the local test server. Both resumed a Warehouse board after reload, picked up loot, equipped two tools, entered the finale and saved an unlock. Equipment choices and intel were checked at phone and desktop widths. Additional simulated connections covered changing loot, replacing equipment and the deadline indicator across turns, including reduced motion and screen reader text.

[Self-play](bench/heist-results.md) compares all 12 equipment pairs on fresh deals at each security level and measures actual Corp card use on each plan. The [server test](tests/server/heist.test.ts) covers admission, gear restrictions, limited intel after a missed job and persistence. The [Corp tests](tests/heist/corp.test.ts) check all nine plan and ice combinations, including agreement between earned reports and actual setup, and earlier edition deals.

## Heist kits and scouting · November 29, 2026

Rules fingerprint `2-4a045703f297c1e4`. All 1,388 tests passed with isolated PostgreSQL schemas. The first run had one connection reset in the public guest test. The full rerun passed. All 15 heist rules and collection tests also passed under Bun. TypeScript, the 473-clip voice check and the production build passed. The build covered 859 of 864 rulings with five documented exceptions.

Reproduced the Warehouse request failure against a pre-Heist local server. Chromium showed the new compatibility warning there and opened a playable Warehouse after the server update. On an isolated server, fresh and migrated guests resumed after a reload, selected support kits, played all three jobs and returned to their collections. One Security III guest missed the Warehouse bonus deadline but kept its HQ report, then got the R&D report and a bonus at the lab. See the [paired self-play results](bench/heist-results.md) for difficulty, collection progress and the effect of choosing a plan after scouting.

## Home menu · November 29, 2026

All 1,382 tests passed. TypeScript, the 473-clip voice check and the production build passed. The rules fingerprint is unchanged.

Headless Chromium opened every home destination as a guest, including the multiplayer sign-in prompt. A returning guest with a skirmish and a heist in progress could resume either board. After concession, Continue heist opened the debrief. Tab traversed the menu with visible focus and Enter opened Match history. All destinations fit on the initial guest screen at nine viewport sizes from 320 × 568 to 1440 × 900, including 568 × 320 and 844 × 390. On a simulated 740 × 760 folding display, no home button crossed the 20-pixel hinge in either orientation.

## Jinteki heist · November 29, 2026

Rules fingerprint `2-b5567acd181f6a3c`. All 1,382 tests passed with isolated PostgreSQL schemas. TypeScript, the 473-clip voice check and the production build passed. The build covered 859 of 864 rulings with five documented exceptions. All nine heist rules and collection tests also passed under Bun.

[Heist playtests](bench/heist-results.md) cover first attempts, collecting signatures, the bonus decision, a comparison of opening grips and both higher-security rules. The [server test](tests/server/heist.test.ts) checks stage admission, persistence across store instances and banking a pickup after a loss. The [rules tests](tests/heist/rules.test.ts) cover both objectives, the deadline, immediate wins and lethal accesses.

Headless Chromium exercised the briefing, risk choice, post-job rewards, wins and losses, and the Security III unlock with a real local game server. The automated Runner sent ordinary board commands. Reloading resumed an active job and preserved confirmed guest unlocks. A separate simulated guest session checked the Perfect heist debrief and layout at widths from 320 to 1441 pixels. These checks do not measure human pacing or motivation.

## Score areas and tutorial reveals · November 29, 2026

Rules fingerprint `2-6b76646b93cbb5e9`. All 1,368 tests passed with temporary PostgreSQL. TypeScript, the 473-clip voice check and the production build passed. The build covered 859 of 864 rulings with five documented exceptions.

Score-area tests cover passive effects, stolen cards, duplicate titles, the last counter, deferred effects and transfers between seats. Chromium checks from both seats at 1440 × 900, 1280 × 720, 768 × 1024, 390 × 844 and 568 × 320 covered full, clipped and hidden trays. The Corp used a stolen Next Big Thing from the tray or popup, drew four and saw the spent card move down. Returning keyboard focus after closing the popup left the tray clear. Older replays without effect metadata use agenda counters as a fallback.

The [lesson walkthrough](tests/audit/lessonSequences.mjs) passed for all nine scripts with motion enabled and with `STILL=1` on desktop and both phone orientations. The first run was clickable during the reveal. Intermediate frames showed the HQ border, icon and action cue from both perspectives. The Corp sees HQ after keeping their hand. Archives appears after the Runner ends the turn, clear of the agenda flight. The two opening endings and changes of reading focus on Cleaver were checked down to 320 × 568. Touch and small displays were emulated.

## Tutorial and UI motion · November 29, 2026

Rules fingerprint `2-4d2e7613e4b2963e`. All 1,364 tests passed with temporary PostgreSQL. TypeScript, the 473-clip voice check and the production build passed. The build covered 859 of 864 rulings with five documented exceptions.

After building, run `node --experimental-strip-types tests/audit/lessonSequences.mjs` with Playwright and Chromium. Repeat with `STILL=1` for reduced motion. Both passes completed the scripted portions of all nine lessons at 1440 × 900, 390 × 844 and 568 × 320. The walkthrough renders opponent moves and tries the first run while HQ is appearing. At 1440 × 900 the first card moved from y=386 to y=618 over the reveal. A separate frame check confirmed that a mid-glide click or tap started one run across five sizes. The short-screen walkthroughs also showed the ice install, draw, breaker install, rez, break, breach and final score.

The run, payment, order, hosting, reaction, prevention and multi-choice walkthroughs passed. Additional checks covered the first three lessons and The Price into Overclock at 320 × 568, around the 680-pixel layout breakpoint and with a 34-pixel hinge in both orientations. No highlighted target crossed the hinge. In the five-source payment, the amount buttons stayed at the same height. The ready heap shortcut no longer moved the board down by 40 pixels.

Menu checks used local account, lobby and history fixtures. The portrait speaker panel held its position across 20 opening lines. Home, deck selection, Workshop, puzzles, history and spectator settings were checked with short and long content. Long descriptions can still grow a panel, and short screens can require scrolling through lesson text. These were Chromium checks with simulated touch and folds. Physical devices and other browsers remain unverified.

## Repeatable orders and production monitoring · November 29, 2026

Rules fingerprint `2-444e4cb584d8176a`. All 1,364 tests passed using temporary PostgreSQL, including a Bun restart and rewind during a queued turn. TypeScript, the 473-clip voice check and the production build passed. The build covered 859 of 864 rulings with five documented exceptions.

The [order and chained-reaction walkthroughs](REACTION_AUDIT.md) passed in animated Chromium at 1440 × 900, 390 × 844 and 568 × 320. They include three consecutive Corp turns, a nested Runner draw, a changed final payout and cancellation. The engine tests also cover invalid orders, duplicate copies, reordered menus and Svyatogor trashing a queued card.

A Bun guest game sent metrics to a local OTLP receiver. Database tests covered rolled-back commands, run outcomes and rewinding to a different winner. Both dashboard definitions and five publisher tests passed. An offline Prometheus engine evaluated all 59 panel queries against synthetic data, including two releases, stale samples, zero wins and concessions. Production collector delivery and Grafana rendering still require [rollout verification](monitoring/README.md#verify-after-rollout).

## Busy turns, hosting and credit sources · November 29, 2026

Rules fingerprint `2-dfeef312c593fc3c`. All 1,357 tests passed with temporary PostgreSQL. TypeScript, the 473-clip voice check and the production build passed. Of 864 rulings, 859 are covered by passing tests and five have documented exceptions.

Animated Chromium walkthroughs passed from both seats on desktop (1440 × 900) and simulated portrait and landscape phones (390 × 844 and 568 × 320). See the [16-trigger position](REACTION_AUDIT.md) and [11 hosting and payment positions](HOSTING_AUDIT.md). The rapid hand-to-host install passed 18 repeats at 568 × 320, including three where Chromium classified the second tap as a double-click.

The earlier selection, prevention and run sequences passed. The reduced-motion control sweep covered all 613 cards with both inputs. It began before the rapid-tap fix. Moon Pool and Strike Fund exceeded Chromium’s 1.5-second timeout during concurrent checks and passed on rerun. All nine lessons passed at each size on an isolated rerun with a longer timeout. No guided button press in that run exceeded one second.

The route audit found no unreachable or indistinguishable offers in 227,191 Smart decisions (1,370,790 offers) and 84,404 manual decisions (221,781 offers). Those samples overlap. They check access to controls. The walkthroughs test how specific sequences play out.

## Chained abilities, prevention and nine lessons · November 29, 2026

Rules fingerprint `2-35c0dbc8d83dd966`. All 1,353 tests passed with temporary PostgreSQL. TypeScript, the 473-clip voice check and the production build passed. The build covered 859 of 864 rulings, with 5 documented exceptions.

[Eleven repeatable positions](REACTION_AUDIT.md) passed from both seats in animated Chromium at 1440 × 900, 390 × 844 and 568 × 320. All nine [lesson scripts](story/RULES.md) passed through their guided controls at each size, including the first real failed run and the independent-play handoffs. We have yet to evaluate this sequence with first-time players.

Using the same 1,200 randomized game seeds starting at 1, the order resolver opened 1,763 menus, down from 2,353 before this pass. Those counts include menu visits during replay verification. Individual games diverged. The reduction applies to this sample. All 60 replay checks passed.

The previous run and card selection walkthroughs and offer checks passed before the final change to draw attribution. Smart timing covered 227,330 decisions and 1,370,472 offers. Manual timing covered 84,392 decisions and 221,744 offers. The checks overlap. Neither found any unreachable actions or indistinguishable labels.

## Card decisions in motion · November 29, 2026

Rules fingerprint `2-db144506770eb7c0`. All 1,344 tests passed with temporary PostgreSQL. TypeScript, the production build and the 473-clip voice check passed. The [timing and access](RUN_AUDIT.md) and [selection](CHOICE_AUDIT.md) notes cover the controls and decisions.

The reduced-motion Chromium control sweep passed for all 613 cards on desktop and simulated touch, including alternate faces. Nine repeatable Chromium sequences passed with animations on at 1440 × 900, 390 × 844 and 568 × 320. Separate checks included 320px touch, reduced motion, rapid installs, reordering identical copies, alternate identity faces and blocked or paid access. We played both seats through Adrian Seis, Konjin, an advanced Urtica Cipher and ZATO City Grid. Checked that a short landscape screen keeps the choices visible following a bid.

Smart timing covered 228,721 decisions and 1,375,398 offers. Manual timing covered 84,379 decisions and 221,713 offers. These checks overlap. Neither found inaccessible actions or indistinguishable labels.

## Runs and access · November 29, 2026

All 1,341 tests passed with temporary PostgreSQL after the build finished. Running the tests during the build had failed the exact bundle hash check. TypeScript, the 473-clip voice check and production build passed.

The [run and access audit](RUN_AUDIT.md) lists 81 cards involved in selected walkthroughs from both seats. Three repeatable run sequences and the four earlier multi-step choice sequences passed with animations enabled on desktop and portrait and landscape phone layouts. Smart timing covered 228,688 decisions and 1,375,184 offers. Manual timing covered 84,346 decisions and 221,499 offers. The two checks overlap. Neither found an inaccessible action or indistinguishable label.

## Multi-step card choices · November 29, 2026

All 1,336 tests passed, including WebSocket and recovery tests on temporary PostgreSQL. TypeScript, the voice check and production build passed. The [choice audit](CHOICE_AUDIT.md) lists 63 cards played through, branches checked, limitations and four repeatable animated Chromium sequences. All four passed on desktop and portrait and landscape phones with simulated touch.

Smart timing covered 228,647 decisions and 1,374,883 offers. Manual timing covered 84,305 decisions and 221,198 offers. These checks overlap and found no inaccessible actions or indistinguishable labels.

## Progressive lessons and full card audit · November 29, 2026

All 1,323 tests passed including the PostgreSQL tests, up from 1,221. TypeScript, the 473-clip campaign voice check and the production build passed. The [card audit](CARD_AUDIT.md) includes the exact commands, links to named assertion failures from isolated omissions and a [per-card browser report](bench/card-audit.csv).

Played through the guided steps on desktop, tablet and portrait and landscape phone layouts. Checked the expanding board, hand inspection, highlighted controls, rewind and the transition to the full table. Starting without player portraits exposed a turn animation that expected them to be present. Fixed that path and checked with animations enabled. Network tests check the visible parts of the board when progressing, resuming and rewinding.

The control audit with smart priority covered 228,468 decisions and 1,373,804 offered actions. Manual priority with all windows covered 84,230 decisions and 220,764 offers. Both include deterministic cases, so the counts overlap. Neither run found an unreachable action or indistinguishable command label. The browser sweep exercised all 613 cards on both inputs. Separate visual checks included a 117-card Harmony AR Therapy search and a 24-card Kakurenbo selection at seven sizes. Landscape phones now keep the controls beside the scrolling list.

## Learning through a shared agenda

All 1,221 tests passed along with TypeScript, the voice clip check and the production build. The [Runner](tests/story/lessonRunner.test.ts) and [Corp](tests/story/lessonCorp.test.ts) tests check the point totals and the credit difference between stealing and scoring Offworld Office.

In local Chromium, tried both endings of the 5–5 example, reset the score, expanded and closed the card, and used the highlighted controls to finish lesson 1. Checked 320 × 568, 390 × 844, 568 × 320 and 1440 × 900 with reduced motion, plus 1024 × 768 with animations on. Completed both opening lessons on a phone layout and revisited the example without losing the recommendation to play lesson 3. Checked the guided steps in lessons 2–3 at two landscape phone sizes and two desktop sizes, including both Whitespace subroutines at 1280 × 720 and the handover to independent play. These were browser walkthroughs. Beginner comprehension still needs a playtest with new players.

## Per-build changelog

All 1,221 tests passed, along with TypeScript, the production build, eight Bun initializer checks and 13 deployment tests. [Release history tests](tests/server/initialize.test.ts) upgrade a disposable schema from migration 5, check older entries beyond the display window, and verify original timestamps, commits and bullet order. They also cover competing replicas, restarts, skipped builds, repeated note IDs and intentional reuse of text in a new edition. Checked collapsed history, per-build changes and the unchanged rebuild message in Chromium at 390 × 844 and 1440 × 900 using migrated test data supplied to a local connection.

## Temporary guest games and sign-in

All 1,220 application tests passed with disposable PostgreSQL schemas, alongside TypeScript, 473 campaign clip checks, the production build, 20 Bun integration checks and six deployment tests. [Guest retention](tests/server/guestRetention.test.ts) covers deadlines, cleanup and signup across replicas. [Account tests](tests/server/accountAccess.test.ts) cover multiplayer privacy on older guest seats, signing out all devices and expired gateway sessions. The [public quota tests](tests/server/hosting.test.ts) passed five consecutive runs after removing an extra start that exhausted the request budget in an intermediate fixture.

On a 390 × 844 Chromium viewport, started a guest skirmish and opened its history in a second tab. Created an account with a locally issued verification link, checked transfer of the game and card back, then resumed it. Also checked the desktop sign-in gate. Separate intercepted browser checks covered returning to an invite, spectator link and bug report. The initializer ran with separate owner and player logins in an isolated PostgreSQL 14 cluster, including checks for excess grants. No live Google, Cloudflare or mail service, production cluster or image rollout was verified.

## Card runs and drag controls

All 1,202 tests passed with PostgreSQL, along with TypeScript, 473 campaign clip checks and the production build. [Card targets](tests/engine/runTargets.test.ts) cover Red Team, Hannah, Overclock and Direct Access. [Server tests](tests/server/runDrops.test.ts) check illegal, repeated and stale moves, rewinding to a server choice across a restart, run fees and choosing between identical unrezzed ice. The [Conduit test](tests/ui/runReminder.test.ts) compares both players’ displayed bonus with the actual number of accesses when two copies have different counters.

In Chromium with a disposable database, played Jailbreak and Conduit by drag, keyboard or tap. Checked that aiming is private in a two-player room and that both decisions survive replay export and import. Board fixtures covered desktop, portrait and landscape, including stacked ice, offscreen remotes, optional trash, long-press previews, edge scrolling, cancellation and reduced motion. Touch was emulated. No production database or physical mobile device was used.

## Bug reports and decision prompts

All 1,193 tests passed with PostgreSQL, alongside TypeScript, 473 campaign clip checks and the production build. The [report tests](tests/server/bugReports.test.ts) cover seat privacy, abandoned branches, duplicate requests and competing replicas at the daily limit. Checked the runtime grants separately with a restricted role. The [timing tests](tests/ui/prioritySteps.test.ts) exercise responses before the free draw, live and broken subroutines and jacking out after movement. A [card choice regression](tests/ui/cardIntent.test.ts) distinguishes trashing from HQ and revealing a copy in Archives.

Used Chromium and a disposable database to play both seats through the start of the Corp turn. Submitted from Settings, Match, Menu, the result and a replay. Confirmed the selected position survived an opponent’s move, opting out removed it, and neither a full-info spectator link nor an imported file was included. Checked the form at 320 × 568, 390 × 844, 568 × 320, 768 × 1024 and 1440 × 900. No physical mobile device or production database was used.

## Recording slots and history pages

All 1,188 tests passed with PostgreSQL, alongside TypeScript, the 473 campaign clip checks and production build. The [public quota regression](tests/server/hosting.test.ts) covers both seats, legacy saves, the 2,000-slot boundary, reopening at capacity, expiry before cleanup and the separate limit of 16 open matches. The [archive](tests/server/matchPages.test.ts) and [lobby](tests/server/lobbyGames.test.ts) tests check page boundaries, private information, cross-connection updates and progression.

In Chromium with a disposable PostgreSQL schema, browsed 10,000 synthetic history entries, including 8,000 expired results. The initial lobby returned 31 summaries. A 30-row page was about 13 kB. Found a unique expired result at the end of the history, exported from the second page, opened the replay and a local file, and returned to the previous page or search. Checked screen sizes from 320 × 568 to 1440 × 900. Separate checks verified that a story run displaced by newer games could still continue from its latest result. No production data or database migration was needed.

## Public accounts and deployment

All 1,191 application tests passed against disposable PostgreSQL 16. The type check, 473 campaign clip checks, production build and 19 Bun integration checks also passed. The [account tests](tests/server/emailAccount.test.ts) exercise expiring single-use links, simultaneous registrations, linking an existing account, and reconnecting to a private game after a display-name change. The [Google sign-in tests](tests/server/googleOAuth.test.ts) use a simulated provider with signed tokens. Email delivery used a local capture service.

The [deployment tests](deploy/test_push_release.py) check credential scope, release ordering, concurrent updates and rollout readiness against the exact DigitalOcean image. The [mirror tests](deploy/test_mirror_release.py) check allowed registry paths, credential routing and byte-for-byte manifest verification. The [account mail tests](tests/server/mailTransport.test.ts) verify SES request signing and provider selection without sending email. End-to-end delivery from the selected mail provider, sign-in against Google's public client and the first push to DigitalOcean require the configured public environment.

## Portable replays and 90-day retention

All 1,185 tests passed with PostgreSQL, along with the type check, 473 campaign clip checks and production build. The [retention tests](tests/server/replayRetention.test.ts) cover the exact deadline before deletion, a pending rewind, competing database connections, legacy records, a reused room and removal of abandoned branches. A [puzzle regression](tests/server/puzzles.test.ts) checks that starting again preserves the solve.

Imported all three perspectives from 110 generated games (50 random, 60 hard AI). All 73,875 board positions matched. This exposed printed card titles in Corp install previews. The [file tests](tests/ui/replayFile.test.ts) cover that case alongside JSON, gzip, older files, rejected versions, size limits and private perspectives.

In Chromium with a disposable database, exported Corp and Both files, checked playback and the log without game requests, then opened a file in a fresh guest session after the server recording was deleted. Reloading left the guest history empty. Checked the history, expiration notices and replay controls at 320 × 568, 390 × 844, 568 × 320, 768 × 1024 and 1440 × 900. No production database or physical mobile device was used.

## Account card backs

Played a multiplayer match in separate Chromium sessions with a signed-in Corp using Orbit and a guest Runner using Koi. Verified the original N default, room previews, hidden hands, deck popups and animation templates from both seats. Signed in to the same account in a fresh browser context and changed the preference. The first session picked it up, and the active match retained its original designs. Reviewed the room and picker from 320 × 568 to 1440 × 900, including landscape and tablet sizes.

The build, type and voice checks and all 1,178 tests passed. The [account](tests/server/auth.test.ts) and [profile](tests/ui/profile.test.ts) checks cover claiming guest data, synchronization and older saves. The [network](tests/server/network.test.ts) and [spectator](tests/server/spectating.test.ts) checks cover validation, seat ownership, recovery, swaps, rewinds and replays. No database migration or rules change was needed.

## Initial branding and browser-only card backs

Checked the home screen and Settings in Chromium at 320 × 568, 390 × 844, 568 × 320, 844 × 390, 768 × 1024 and 1440 × 900. Used emulated taps, keyboard selection and reload. In the first full Runner lesson, switched from Orbit to Koi while both a facedown root card and sideways ice were on the table. An unrecognized preference from another tab restored Trace. A separate fixture checked both orientations at small card sizes.

The build, type and voice checks and all 1,176 tests passed. Verified both illustrated backs and the browser icons under Node and Bun, including cache revalidation. The Docker asset list was checked by inspection. Game rules, saves and replay contents are unchanged.

## Replay decoder in the integration image

Reproduced the missing module in [the network test](tests/server/network.test.ts) using a local copy of the integration stage’s files. The [Dockerfile](deploy/Dockerfile) now copies the browser’s replay decoder into that stage only. With PostgreSQL, all 71 Node server tests and 16 Bun checks passed in the revised layout. The production runtime is unchanged. This check ran outside Docker.

## Selection controls

Reviewed all 14 native dropdowns. Skill, viewing permissions and perspectives now show their choices directly. The room's format and included sets use the workshop's comparison dialog. Native menus remain for long turn lists, precise credit bids, replay speed, per-window timing policies, catalog sorting and card types when space is limited or both sides are shown.

The build, type and voice checks and all 1,148 tests passed. In Chromium with disposable PostgreSQL matches, checked replay perspective changes, Points, stable controls while seeking, public and full-info spectators, timing overrides and catalog selection. Checked layouts from 320 × 568 to 1440 × 900 including landscape phones. Used simulated requests for room and difficulty setup and synthetic histories for single-turn and partial logs. Checked keyboard selection and saved skill preferences.

## Trace decisions and results

Type checking, the build and all 1,148 tests passed. Checked both seats in Chromium with real engine decisions and a simulated connection at six sizes from 320 × 568 to 1440 × 900. Exercised one-click ties, free evasion, insufficient credits, custom bids, rapid consecutive traces, reduced motion and replay seeking. On the smallest phone, keeping the bid buttons visible leaves about 100 pixels of scrollable board height.

Engine tests cover Winchester, Trebuchet, Scapenet, Flip Switch, alternate funding and restoring an older semantic save between bids. Older positional saves that require exact log wording may fail recovery after a trace. Recorded boards remain available for playback.

## Replay motion and layout

Stepped through 229 recorded Skirmish positions in Chromium at 1440 × 900, 768 × 1024, 390 × 844, 320 × 568 and 844 × 390. The board viewport, sidebar, Play button and seek bar kept their bounds throughout. Checked 4× autoplay on an 18-position lesson with normal and reduced motion at eight sizes, including 568 × 320. At 390 × 844 the lesson board previously varied from 206 to 429 pixels high. It stayed at 356 pixels across encounters and accesses. Small boards still scroll to offscreen runs and installs.

Checked the built client against a temporary PostgreSQL match. Sampled draw, install, play, run, access, steal, rez, break, trash, damage, advance, score and purge effects. Scrubbing cleared flights. A concealed Corp install used a card back in Runner view. Checked both-sides playback, flipping, reduced motion and restoring the live animation speed. Sound selection and cancellation were checked programmatically. Type checking, the voice check, the build and all 67 UI tests passed.

## Replay compression

In Chromium, a 228-move skirmish used 85,267 bytes for the Runner’s gzip reply over WebSocket, down from 1,161,700 bytes. The download shrank from 1,161,618 to 63,865 bytes. All three perspectives decompressed to byte-identical JSON. Checked playback, perspective changes, export at 320 pixels wide, and plain JSON fallback with an older server and with browser decompression disabled. [The multiplayer test](tests/server/network.test.ts) checks both formats and the sharing requirement.

## Choosing decks, match history and replay

Checked Skirmish and multiplayer with Chromium and temporary PostgreSQL schemas at 1280 × 840, 768 × 1024, 390 × 844, 320 × 568 and 568 × 320. Browsed saved, sparring, Worlds and teaching decks, inspected cards from plans, swapped sides and started a match. Two clients confirmed that each player’s choice stayed private in the waiting room. Checked a campaign deck substitution at 320 × 568. Touch was emulated.

Checked history filters, resume, results, direct replay and return navigation on six layouts. Reviewed an agenda win and a flatline. Checked turn and point navigation, playback controls, perspective changes and private exports. Earlier records can lack scores. [Network tests](tests/server/network.test.ts) check history access and score restoration on rewind.

Type checking, the voice check, the build and all 67 UI tests passed. All 30 network, recording and spectator tests passed across runs. One campaign rematch timed out while the build ran. The entire network suite then passed separately with unchanged timeouts. The rules fingerprint is unchanged.

## Browsing identities and filtering cards

Verified the built workshop in Chromium at 1280 × 840, 768 × 1024, 390 × 844, 320 × 568 and 568 × 320 with a disposable PostgreSQL schema. Searched by ability, size and alternate title. Checked a banned identity, keyword help, full-card inspection, keyboard selection, format changes, cancel and apply. Switching identities kept the deck name and cards. Touch was emulated.

Checked catalog filter counts against the results with multiple filters, subtype search and switching from the entire catalog back to the deck’s side. Type checking, the voice check, the build and all 64 UI tests passed. [Workshop search tests](tests/ui/workshopSearch.test.ts) cover identity limits and plural searches.

## Finer Adaptive difficulty and boxed formats

Verified Adaptive Skirmish creation and reload in Chromium at 1440 × 900, 390 × 844, 320 × 568 and 568 × 320. Checked intermediate and Intro labels with simulated snapshots and the longest label on 19 layouts. Verified the format comparison, changing the included boxes, saving and reloading a workshop draft, and creating multiplayer rooms with both boxed pools and a teaching preset. The rules fingerprint is unchanged.

Type checking, the voice check, the build and all 947 isolated Bun AI, engine and ruling tests passed. Under heavy load, several account and network tests timed out. A rerun exposed a campaign test sending a concession while the bot was deciding its opening hand. It now waits for the bot to return control. After self-play finished, all 1,139 application tests passed serially with the original timeouts. See [Adaptive](ADAPTIVE.md#current-evaluation) for the 27,648-game paired comparison and the separate check with safer Runner pilots.

## Adaptive opponents and advanced sparring balance

Started an Adaptive Skirmish and reloaded the live table in Chromium at 1440 × 900, 390 × 844, 320 × 568 and 568 × 320 with a disposable PostgreSQL schema. The current level stayed visible. [Decision tests](tests/ai/adaptive.test.ts) and [server tests](tests/server/adaptive.test.ts) cover adjustment, side-specific learning and rewind.

Type checking, the campaign voice check, the build, all 1,138 application tests and 946 isolated Bun AI, engine and ruling tests passed. The build reports 859 covered rulings and five documented exceptions. See [opponent evaluations](ADAPTIVE.md) and [deck comparisons](SPARRING.md) for the self-play results.

## Live spectators, open hands and advanced sparring

Checked real multiplayer games in Chromium at 1440 × 900, 390 × 844, 568 × 320 and 320 × 568, with emulated touch on small screens. Checked both players’ consent, public and private links, switching seats, refreshing the selected perspective, following moves and revoking access. The [network checks](tests/server/spectating.test.ts) include a spectator on a separate server replica. The [recording checks](tests/server/spectatorProjection.test.ts) cover hidden cards, private logs and rewinds.

Played both opening lessons through to a win on seven layouts. The [lesson checks](tests/server/networkSolo.test.ts) distinguish open hands from facedown ice, hidden cards in Archives and draw order. Guided play can resume after a restart or rewind. Free play closes the opponent’s hand.

Checked all seven new deck guides and selection in Skirmish, multiplayer and the workshop. See [sparring results](SPARRING.md) for 3,600 Architect games across 12 matchups, paired comparisons with the previous AI and [decision tests](tests/ai/advancedSparring.test.ts) for the plays the AI should find.

Type checking, the voice check, the build and all 1,127 tests passed. Repeated the build with the server files excluded as in the browser image. All 936 isolated Bun AI, engine and ruling tests also passed in that source tree. The build reported 859 covered rulings and five documented exceptions.

## Deck names in the browser build

Reproduced a missing server module by running the UI test in a temporary source tree with the browser image’s file exclusions. The [workshop test](tests/ui/deckDraft.test.ts) now checks the exact duplicate names at a Unicode boundary. The [account test](tests/server/auth.test.ts) checks that profile serialization accepts a complete emoji at the name limit and rejects half of one. Both checks passed separately.

## Empty purges

The [engine tests](tests/engine/corpTiming.test.ts) spend three clicks on an empty purge and then score Cyberdex Sandbox. Its free purge is still legal but can no longer pay 4 credits that turn. Also checked counters on either side, the first Sandbox payout and a hosted Physarum Entangler with no counters.

Checked the basic purge and Mavirus access choices in Chromium on desktop and three phone layouts with simulated transport and emulated touch. Empty purges stayed selectable. The dimmed text had 7:1 contrast. Build, type and voice checks and all 1,100 tests passed.

## Match breakers to ice

Played lesson 4 in Chromium with the game engine and simulated transport. Checked the desktop with one-click play on and off and six smaller layouts with emulated touch. Checked the printed regions on Carmen and hover and tap on the examples in the field guide. At 320 × 568 and 568 × 320 the advice and confirmation stay visible when scrolling to the second copy. In coached free play the same warning leaves confirmation enabled.

Tried [all 21 discard pairs](tests/story/lessonBreakers.test.ts). The 19 pairs that keep a decoder and a killer all led to a win after breaking Tithe and Palisade. The [network test](tests/server/networkSolo.test.ts) verifies that a rejected pair leaves the lesson at the same step and a new selection can still win. [Coaching tests](tests/ui/discardAdvice.test.ts) check copies in the grip, heap, rig and stack and withhold advice for an incomplete list. [Course tests](tests/story/course.test.ts) distinguish existing progress from the new lesson. Build, type and voice checks and all 1,097 tests passed. Game rules and the replay fingerprint are unchanged.

## Corp pile icons

Compared the board, pile controls and tooltips in Chromium from both seats. Checked compact and expanded panels, including a playable card in Archives and two-digit counts. At 568 × 320 the full row is readable, and at 320 × 568 all six pile names fit beside their icons in the field guide. Opening Archives as the Runner still conceals facedown cards. Touch was emulated. Build, type and voice checks and all 1,092 tests passed.

## Choosing among plays on one card

Checked the Corp and Runner in Chromium, including desktop keyboard, touch holds, and one-click play on and off. Tapping ⓘ on a crowded hand used to lose the first tap as the card lifted. Checked all eight inspect targets after the fix. At 320 × 568, both the install instructions and the button to reveal and trash Slash and Burn Agriculture fit without scrolling. Played a copy of Petty Cash from Archives and verified the copy in HQ stayed there. Inspected the Basalt Spire from the points tray and the full score area, then spent one counter.

On the board, checked Drago Ivanov, score and overadvance on Luminal Transubstantiation, Conduit, and Cleaver against Pharos. Two selected breaks cost 5 credits and left the tag subroutine intact. Breaking all three cost 6. Checked the inspect targets on overlapping root cards and ice. Touch was emulated. The narrowest trays can shorten long card names, and an arrow may wrap in an overlapping root.

The [card action tests](tests/ui/cardIntent.test.ts) cover competing actions, a lesson that hides an alternative, forfeiture, agenda counters and selective breaks. Build, type and voice checks and all 1,092 tests passed. The rules fingerprint is unchanged.

## Facedown advances and ambushes

Checked Urtica Cipher on a disposable Chapter 5 Corp board in Chromium with one-click play on and off. The inspect button offers both actions without spending anything. Two advances left the trap facedown. Another tap with no clicks left opened the panel, where the Corp could still choose Rez. Both actions fit without scrolling at 844 × 390 and 568 × 320. Touch was emulated. The [board test](tests/ui/board.test.ts) checks the click and credit costs and the Runner’s view of the counters after each advance. Build, type and voice checks and all 1,088 tests passed.

## Saved decks and the compact decklist

In Chromium, Wrecking Crew showed all 15 distinct card titles at 1440 × 900 and 10 at 390 × 844, up from 6 at each size. Checked deck actions across 10 layouts with emulated touch and hinges, including a 120-character name, cancellation, dirty drafts and reloads. The workshop keeps larger quantity buttons on touch screens. Narrow panes omit subtype labels and retain full card details on tap.

With two browsers signed into a temporary account, renaming on one disabled a pending deletion on the other. Deleting the selected deck in Skirmish selected a sparring deck on the same side. [Profile tests](tests/ui/profile.test.ts) cover concurrent account edits and deletions. [Copy naming](tests/ui/deckDraft.test.ts) also checks the server save limits. Guest tabs pick up library changes through browser storage. Simultaneous guest writes can still race. Build, type and voice checks and all 1,087 tests passed.

## Deck workshop and formats

Checked the workshop in Chromium on desktop, tablet and phones down to 320 × 568 and 568 × 320. The ten layouts included four simulated foldable configurations. Checked both list and gallery views, keyboard search, hover and long press, filters, imports, quantity limits and editable drafts. On short landscape screens, open Filters to see the active selections. A full result row remains visible at 568 × 320. Touch and hinges were emulated.

Retested Enter when opening a second dialog, preserving unsaved changes while switching decks, and Test followed by a return to the workshop. Verified Standard defaults, explicit teaching pairs and a new Corp deck inheriting a System Gateway room’s format. All 613 cards ranked first for their own printed title in the full catalog. [Search tests](tests/ui/workshopSearch.test.ts) cover alternate faces, spelling, phrases and printed stats. [Import tests](tests/ui/deckText.test.ts) cover repairable and unsavable quantities. Build, type and voice checks and all 1,084 tests passed.

## Multiplayer rooms, live play and results

Exercised private invites and public seats with separate Chromium profiles and temporary PostgreSQL games. Checked 1440 × 900 desktop and emulated touch at 320 × 568, 390 × 844, 568 × 320, 844 × 390 and 768 × 1024. Tried guest and account seats, denied clipboard access, same-tab invite links, invalid and closed rooms, competing joins, preset and constructed decks, deck inspection, workshop return and reserved seats across reconnects. Long names can be shortened on the board and room tiles. Chat shows the opponent’s full name.

Checked unread messages, scrolling while receiving chat, offline status, accepting a rewind, declining and withdrawing offers, sharing a replay and swapping sides. Both seats returned to the room. An old result stayed open when reviewed after the next game began. The [network tests](tests/server/network.test.ts) cover private presence after restart, rejected stale offers, side agreement and deck privacy. Build, type and voice checks and all 1,080 tests passed.

## Music, action sounds and dialogue

Rendered all 33 synthesized cues in Chromium separately, in a burst at 45 ms intervals and with a queued ending cancelled. Each music arrangement ran for 170 seconds. The five arrangements lost less than 0.6 dB RMS in mono. A 43-second stereo sample at the default slider levels with dialogue and a run peaked at −3.9 dBTP after MP3 encoding. These were signal measurements. The mix still needs a listening check on speakers and headphones.

Traced a flatline, the different endings for both seats and an accepted solo rewind in disposable Chromium games. Checked audio activation, mute, settings persistence, playback under dialogue and simulated tab visibility at 320 × 568 with touch and 1440 × 900 with a mouse. [Engine-backed tests](tests/ui/tableSounds.test.ts) cover private accesses, run endings, rez and derez, combined breaks, advances and flatline. Build, type and voice checks and all 1,079 tests passed.

## Rewind after a result

In isolated Chromium games, rewound the same flatline from Victory as the Corp and Defeat as the Runner. The earlier board matched exactly. Both seats chose a different move and resumed after refresh. Checked 1440 × 900, 390 × 844, 320 × 568 and 568 × 320. On a short landscape screen the result actions can sit below the fold. In chapter 1, rewinding and winning again preserved both story choices into chapter 2.

With two players, declined a rewind, chatted during a pending request, reconnected on a phone and accepted from Replay. Both players returned to live play. Sharing the full replay then closed rewind. The [server tests](tests/server/recording.test.ts) also cover stale votes and rematches. The build, type and voice checks and all 1,074 tests passed.

## Second Shift · fourth edition

Played both opening chapters with isolated PostgreSQL games in Chromium. At 320 × 568 with emulated touch and 1440 × 900 with a mouse, completed four missions in 101 board actions. Tried both people answering the call and both decks for chapter 3. All 140 lines and choice responses checked in those sequences started the expected recording. All 24 opening lines fit the smaller phone without scrolling. The optional call-log document and briefing details can scroll. Also checked scene boundaries and objective trackers at 568 × 320, 390 × 844 and 768 × 1024.

Checked the 78 new recordings against the script using provider transcripts and separate offline transcription of the mastered MP3s. Reworded and re-recorded several lines. The campaign references 473 local clips. These checks cannot establish how clearly a first-time listener will understand the voices or story.

The [story tests](tests/story/story.test.ts) walk all 32 routes, including the deck choices and both final seats. Checked a third-edition save at the scene, response and match boundaries. It retains its chapter, choice and match. In-progress conversations restart at the beginning of the scene in the new edition. New saves resume at the exact line. The rules fingerprint and replay schema are unchanged. The build, type and voice checks and all 1,072 application tests passed.

## Board responsiveness and self-play performance

Compared with `52a2cba` on an Apple Silicon Mac. The engine builds one fresh list of active cards in trigger order. The AI builds its card index and estimates on demand within each decision. The engine can see changes between effects without invalidating a cache.

| Local benchmark | Previous | Revised |
| --- | ---: | ---: |
| Master self-play, decisions per second | 12,596 | 16,731 |
| Elapsed time for 288 games | 5.45 s | 4.10 s |
| Card renders from 24 pointer crossings between servers | 456 | 0 |
| Time for 256 keyboard focus changes between servers | 249 ms | 91 ms |
| Lesson and printed card text update with a changing hand | 0.38 ms | 0.03 ms |

Self-play medians use four fresh Bun 1.4.4 processes per build, in ABBAABBA order. Each process played all 12 sparring pairs and made 68,676 decisions. Run from this directory with `SPARRING=hard AI_STATS=json bun --no-env-file selfplay.ts 24 perf25`. Separate runs with `AI_DIGEST=1` matched every recorded input and final frame across the 288 Master games, 108 games covering all difficulty pairings and 168 Master games from the deck library. Some deals overlap. Across 2,532 fixed seat views, all 7,596 choices and memory updates at the three difficulty levels matched. All 2,532 hints matched as well.

Chromium measurements used production React. The board had eight reachable servers and 19 cards. Focus timing includes a layout read after each move and uses the median of three runs. A separate 300-update fixture displayed one lesson paragraph and Conduit’s rules with a different six-card hand on each update. These measure work in the browser, excluding paint and animation duration. Highlighting a target now changes only its visual markers. Legal plays are grouped by card once per menu, and unchanged printed rules and keyword help can skip rendering.

Verified dragging ice to a new remote, starting a run, highlighting the right copy of a breaker and clearing previews. Followed 120 steps across five lessons at 320 × 568 with emulated touch and 1440 × 1000 with a mouse. Checked 170 live references and keyboard dismissal. Compared title matching on all 620 printed faces. [Board tests](tests/ui/board.test.ts) check independent plays from HQ and Archives. [Reference tests](tests/ui/boardReferences.test.ts) check hidden cards, full names, apostrophes and server numbers.

Resumed 12 synthetic matches from the previous rules fingerprint, checked all 912 historical frames and confirmed the same next input and board. The build, TypeScript, 462 voice checks, 1,072 application tests and 914 isolated Bun AI and rules tests passed. Rules fingerprint `2-9684444a0bd060b6`. No schema change.

## Keyword help and locating cards

In temporary PostgreSQL games, followed five guided sequences at 320 × 568, 568 × 320 and 1440 × 1000 in Chromium. Checked 252 live references across 180 steps. Dismissing a highlight restored the previous view and left the pending action reachable. Also checked focus, Escape, repeated taps, a quick switch between Conduit and R&D and the different apostrophes in Tomorrow’s Headline on phone and tablet. On touchscreens with room above the lesson, a definition opens there to keep adjacent references tappable.

In Pressure Test, checked hover, long press, keyboard navigation and the info button next to Pharos’s subroutines. Reading help kept the same selected lines. Broke the second and third subroutines, took a tag from the first and read the help in the recap. Checked the card inspector and guides on desktop and emulated mobile. Splitting text into terms preserved the wording of all 1,484 printed faces and rulings.

The [reference tests](tests/ui/boardReferences.test.ts) check that a facedown card cannot be located by guessing its name, and distinguish the current encounter and a selected copy from duplicates. The build, type check, voice check and all 1,071 tests passed.

## Card symbols and prices

Played the first four guided sequences in Chromium at 320 × 568, 568 × 320 and 1440 × 1000 with temporary PostgreSQL games. Checked 150 steps for shorthand in visible text, accessible labels and native tooltips. Reviewed score and access layouts at eight sizes, including a tablet. Mobile checks used emulated touch.

Checked the card and ruling catalog for unrecognized symbol markup and inspected ten cards at phone and desktop widths. Checked the word equivalents of variable costs, repeated clicks, signed credits and prices from older recordings. Printed clicks use the clock. The guide connects it to the diamonds on the board.

The build, type check, voice check and all 1,069 tests passed. The [payment checks](tests/rulings/actionRulingsRuns.test.ts) and [trace and psi checks](tests/rulings/corpRulingsIdentities.test.ts) select numeric amounts and verify the outcomes. The [recording tests](tests/server/recording.test.ts) cover selective breaks, restart, replay and rewind.

## Reading cards and trashing a tagged Runner’s resource

Checked all 13 Explain prompts in the first three lessons at 320 × 568, 568 × 320, 390 × 844 and 1440 × 1000 in Chromium with temporary PostgreSQL games. Explored all five printed cards in the field guide and opened the reader from Sure Gamble’s details. Closing it preserved the pending move. Checked the enlarged click symbol on Conduit, keyboard access and tapping a printed region. Mobile checks used emulated touch.

In Catch a tagged Runner, selected Trash on Telework Contract, cancelled, then confirmed the action. The [Corp lesson test](tests/story/lessonFlatline.test.ts) checks the click, credit balance and remaining tag.

The [Runner lesson test](tests/story/lessonRunner.test.ts) checks 1, 2 and 3 cards accessed on consecutive turns. A separate [Conduit test](tests/engine/runTraversal.test.ts) checks the exact cards seen with an existing counter on a basic run and a run started with Conduit. Declining the next counter leaves the existing ones in place. The build, TypeScript checks, checks on 462 voice files and all 1,069 application tests passed.

## Following a lesson and looking up a term

Played the seven guided sequences in Chromium with isolated PostgreSQL games. All 88 moves were tappable before browser auto-scroll at each of 320 × 568, 390 × 844, 568 × 320 and 734 × 390. Checked the first rig install, the pan from Conduit to Unity, a wheel interruption, rotation and both introductory lessons with reduced motion. On tight screens the next control takes priority over an offscreen run or install effect.

Inspected 84 guided cards across phone, tablet and desktop layouts. The inspect button cleared the action label and opening it did not advance the game. Sampled the gold and blue highlights after five seconds. Both still pulsed without moving their targets. Reduced motion left steady outlines. Compared the credit gem with the printed Sure Gamble and checked balances, prices and recent changes.

Checked the glossary against all 79 lesson paragraphs and 613 card titles. Opened definitions from the course picker and both introductory lessons with touch, mouse and keyboard. Checked Escape, the accessible description of the next move and the placement of definitions alongside the board in landscape. Replayed Cover your tracks with the mouse resting where the next instruction appears. The Steal agenda button stayed accessible.

The build, TypeScript, 462 campaign voice checks and 1,068 application tests passed. Mobile checks used emulated touch in Chromium.

## Following played cards and moving servers

In a two-player match, followed Petty Cash from HQ to Archives, then from Archives out of the game. Checked Hedge Fund, Sure Gamble, Harmony AR Therapy, Jailbreak and Spin Doctor. Opened Removed from both seats and rejoined without replaying the animation. Checked consecutive operations at Quick and Steady. Rapid input can cut a reveal short. The source and destination stay in Recent changes. A picker can cover the board, so Spin Doctor’s picker also shows that the card has already left the game.

Created remotes with ice and with a root card, cancelled and reopened the install target, overlapped two root cards, and trashed the last card in a remote. Across 18 rapid installs the animated endpoint was within one CSS pixel of the settled card. An offscreen installation skips the flight. Browser checks used Chromium on desktop, portrait and landscape phone layouts, with emulated touch and reduced motion. Also checked rapid plays on a tablet layout.

Five new tests cover the timing and visibility of payments, discards, removals and temporary set-asides. They include the next-turn expiration of SYNC Rerouting and a client missing the choice during Harmony AR Therapy. The build, TypeScript, campaign voice checks and 1,068 application tests passed.

## Changing turns

Checked 40 turn changes from both seats in Chromium at 320 × 568, 390 × 844, 568 × 320, 768 × 1024 and 1440 × 1000. The identity and filled clicks lit up for the player whose turn began, even when the opponent had priority. Checked the immediate and deferred Corp draw, Sable’s mark, acting during the cue, rejoining and reduced motion. On a short screen the divider can scroll out of view. The identity and clicks remain visible.

Checked that Hedge Fund and Sure Gamble still revealed their art and that success, jack-out and Palisade’s stop each replaced the turn caption. The build, TypeScript, campaign voice checks and 1,063 application tests passed.

## Identifying the mark

Played both seats with Sable marking Archives on consecutive Runner turns, then R&D. Checked that each identification revealed once, tapping the MARK tab started the run immediately, and rejoining kept the tab without replaying the reveal. The tab cleared on the Corp turn. Checked desktop, portrait and landscape phones and reduced motion in Chromium with emulated touch. At 568 × 320 the full tab remained visible after three rapid ice installs.

The build, TypeScript, campaign voice checks and 1,063 application tests passed. A regression test checks both seats when consecutive turns mark the same central and the client missed the intervening clear.

## Following the outcome of a run

Checked both seats in Chromium with desktop and emulated touch layouts at 320 × 568, 390 × 844, 568 × 320, 734 × 390, 768 × 1024 and 1440 × 1000. Jacking out of HQ, accessing HQ, reaching empty Archives and being stopped by Palisade on R&D each showed one outcome. Leaving an accessed card during the animation advanced the game immediately. Checked the guided HQ and Conduit runs, reduced motion and reopening a match. The divider can be out of view on small screens. The player panel also shows the result.

The engine tests check prevention with Lucky Charm, the position after passing ice, stops caused by upgrades, hidden sources, success after redirection and encounters outside a run. The build, TypeScript, campaign voice checks and 1,062 application tests passed.

## Starting runs and drawing into an overlapping hand

On both seats, checked a direct run on open HQ, Conduit into two pieces of ice on R&D, and Jailbreak with a separate server choice. Across 30 runs at 320 × 568, 390 × 844, 568 × 320, 768 × 1024 and 1440 × 1000, the trail ended within one CSS pixel of the settled marker. Checked the guided Conduit run after the board scrolled, reduced motion, early jack-out and reopening a run. The engine tests cover declining and accepting an additional run cost, hidden sources, redirection and encounters outside a run.

Reproduced the mandatory draw on turn two of **Protect an agenda**. Checked that Superconducting Hub takes the press in the overlap while Karunā is invisible, then Karunā lands on top with its cost visible. Checked hover, focus, dragging from the overlap, interrupted draws, Spin Doctor and VRcation. Browser checks used Chromium and emulated touch.

The build, TypeScript, campaign voice checks and 1,059 application tests passed.

## Last change for each player

In a two-player match, checked that each player's last change remained readable after the highlight faded, through a pass and through an opponent's action. Checked that hidden cards stayed private and that rewind and replay cleared stale details. Checked the history dialog and both player panels at 320 × 568, 390 × 844, 568 × 320 and 1400 × 930 in Chromium, including emulated touch and reduced motion.

The build, TypeScript, campaign voice checks and 1,057 application tests passed. The history tests include 40 consecutive decisions affecting only one player and a switch from a private draw to a public view.

## One course on both sides of the table

Played through the seven lessons on a disposable local server. Both unassisted Conduit runs reached R&D. After the scripted openings, the AI finished both starter games. A 5–7 Corp loss offered the Runner game. An 8–0 Runner win brought the course to 7 of 7. Checked progress, existing saves, concessions, skipping wins and returning to unfinished lessons. The new Corp exercise checks public grip size, the price of trashing a resource, the tag spent on End of the Line and the exact flatline threshold. With a fourth card in hand the Runner survived with no cards left.

In Chromium, checked the result buttons and seat switches on portrait and landscape phones. Rechecked Conduit’s Yes/No prompt and the Reality Plus choice at 320 × 568. Checked the shared SVG controls in navigation, campaign, deck workshop and play. Used both seats to check hover and keyboard focus, touch holds, tap, Enter and Escape on credits, clicks, hand, deck, discard and score. Holding a pile showed help without opening it or taking an action. These checks used emulated touch. No physical devices or Safari were tested.

The build, TypeScript, campaign voice checks and 1,055 application tests passed.

## Learning on the board and reading compact matches

Played all six guided sequences on the built app in Chromium with disposable PostgreSQL databases. Replayed both seats at 320 × 568 and 390 × 844, all four Runner lessons at 734 × 390 and both Corp lessons at 1440 × 1000. Checked the first hand, Draw 1, the New remote label, action targets and the handoff to independent play. Advanced three times and scored without the guide in First Corp game. The new HQ exercise finished with 2 points, 0 tags and 1 credit. Its engine test checks the temporary run credit, both tag sources and each removal cost with reversed, unlabeled action menus.

Checked the compact match menu, Resume, opening inspection tips and status badges with touch, mouse and keyboard. Checked all 57 identity faces across nine viewport sizes. Held cards on the board and in dialogs to read them, then released and dismissed without playing them. Hidden cards showed only public information. Touch and split screens were emulated in Chromium. Physical devices and Safari remain untested.

The build, TypeScript, campaign voice checks and 1,051 application tests passed.

## Bringing overlapping cards to the front

In Chromium, moved across three root cards in both directions from both seats. Checked which card appeared on top, which one opened in the preview and which one received the click. The Runner saw only backs and public counters. Checked Tab, inspection, advance and rez. Each of three ice layers kept its mouse target when another came forward.

On emulated phones down to 320 × 568, inspected and rezzed three consecutive pieces of ice. The previous tap no longer covers the next encounter. Checked the Inspect buttons beside double-digit strength on phones and tablet. The build, TypeScript, voice checks and 1,050 application tests passed.

## Empty ice rows

In Chromium, installed Offworld Office in a new remote, then opened the split install control for Anoetic Void. The Corp’s empty ice row stayed 48 px high at 1440 × 1000 and 47 px at 390 × 844. The trash button cleared the label and opened the chooser. Checked both seats with no ice and with one central protected. At 0, 75 and 175 ms into the resize, the distance from the frame to the empty row’s divider varied by less than 1 px. The root itself still grows to fit the first upright card.

## Overlapping server roots

Checked two to five upright cards in remotes and central roots in Chromium. Each exposed strip has its own button. Card flights use the full artwork, while access and advancement trails target the exposed portion. The root stays in the order supplied by the engine.

From the Corp seat, installed Anoetic Void in front of Offworld Office, advanced the agenda twice and scored it. The upgrade remained unrezzed and returned to a single-card layout. Checked rapid advances, upgrades on either side of an agenda, inspection, and keyboard access. From the Runner seat, clicked a root card to run, chose accesses out of order, and stole, trashed or left cards. Checked concealed art and visible counters after other cards left. Tested desktop, tablet and emulated phones down to 320 × 568. Large roots can still require horizontal scrolling.

The browser build, TypeScript, 462 voice checks and 1,050 application tests passed. No rules or save changes.

## Server edge tabs

Both seats in Chromium kept the same server frames and card positions within the row when a run started on defended R&D or undefended HQ. Clicks and taps beyond the border worked. The attacked server showed **Running**. In Archives, **Plays** opened the archived Petty Cash and **Choose** recovered the selected card with Corporate Hospitality. Checked keyboard access and tab visibility on returning from the picker.

Selected and canceled an install, added a second piece of ice, and installed into an occupied root. Clicks and desktop drops on the trash control opened the appropriate review. An unaffordable ice install and a mandatory root replacement both required review. At 320 × 568 and 568 × 320 the split control fit a 91 px server without widening it. Also checked 390 × 844, 734 × 390, 768 × 1024 and 1440 × 1000. Touch checks used emulation. A short mat can still scroll to expose a choice or breaker, and a new remote can require horizontal scrolling.

The browser build, TypeScript, 462 voice checks and 1,050 application tests passed. No change to game rules or saved decisions.

## Ice resolution and responsive board motion

[Cascade tests](tests/engine/cascades.test.ts) cover capped credit loss, duplicate end-the-run instructions, damage prevention, a replaced instruction, flatline, nested ice, prevented run endings and a jack-out between hits. [Brân](tests/engine/serverInstall.test.ts) trashes itself without disclosing the hidden install. The per-row credit readout covers the main pool. Reactions get their own resource feedback. Recent changes can retain up to eight completed resolutions from one input. Recordings without this optional feedback still verify against board state.

Checked Pharos, Whitespace and Karunā in Chromium with both seats and reduced motion. On a 734 × 390 landscape screen, Karunā’s jack-out buttons sit side by side. The ice title opens the card during the choice. Long subroutine lists can scroll.

In temporary two-seat games, installed Palisade and Ping on R&D, created a remote with Spin Doctor, drew into an overflowing hand, installed programs and trashed a program immediately. At 1440 × 1000, selecting ice kept R&D centered. The first layer grew the visible server frame from 205 to 288 px without scaling the title. Checked desktop, tablet and simulated phones down to 320 × 568 and 568 × 320. Measured less than 1 px of displacement on surviving hand cards when redirecting a draw mid-animation. A held touch pauses the moving row. An intentionally redirected click was rejected. These checks used Chromium, including touch emulation.

Installed Offworld Office and clicked its landing spot with a browser click count of two. The advance registered during the flight. Repeated with move acknowledgments delayed by 1.3 seconds while delivering board updates normally. The action marker stayed hidden during the flight and returned on landing. Also checked three rapid advances, a fourth click in the same burst and a fresh click to score. Only the fresh click scored.

All 1,050 application tests, 904 isolated Bun tests, TypeScript, 462 voice checks and the browser build passed. Rules fingerprint `2-1a4c0f6d3c6d630b`. No database or replay schema change.

## Advancement trails and server titles

In an isolated Chromium game, advanced Offworld Office twice and placed two counters with Seamless Launch. Checked the trail from both seats, including after the operation faded. The target stays facedown for the Runner. Checked reduced motion, rejoining, and three rapid advances followed by a score. Screen sizes ranged from 320 × 568 to 2100 × 1440. Hover and keyboard focus enlarge root cards toward the ice, preserving the original 4 px gap at the heading. On simulated tall stacks, clicks on the sticky title still reach the title when a focused agenda scrolls underneath.

[Payment and placement tests](tests/engine/resourceChanges.test.ts) check the selected credit account using a stand-in ability, the played copy of Seamless Launch and a hidden donor for Hearts and Minds. [Board tests](tests/ui/boardChanges.test.ts) check duplicate targets and a missed decision. Only a single placement that explains the entire increase gets a trail. If the source is unavailable or several effects changed the balance, the card still shows the net change. Recording verification continues to compare the actual balances.

All 1,043 application tests, 897 isolated Bun tests, TypeScript, 462 voice checks and the browser build passed. Rules fingerprint `2-0b89d5f15d23a842`. No database or replay schema change.

## Run position and upright installs

In an isolated Chromium game, checked both seats through two layers of ice on R&D, a breach, a run on undefended HQ and a jack-out. Checked back-to-back runs, rejoining and reduced motion. On simulated phones at 390 × 844 and 568 × 320, the arrow points toward the root, moves past each ice before the continue decision and stays visible on an unprotected server.

[Run tests](tests/engine/runTraversal.test.ts) follow Sisyphus Protocol forcing a second encounter with passed ice, Proprionegation redirecting the run mid-encounter, and the subsequent approach and breach of Archives. Both seats see the same distance to the root. A standalone encounter or breach has no run path. Older recorded frames can omit the path.

Compared Runner views of a hidden Spin Doctor, Embedded Reporting and Amaze Amusements installed in the same slot. The card back, trajectory, timing and color matched. Checked DZMZ Optimizer and Telework Contract, rapid installs and scrolling to a new remote on a phone. Hosted cards without a board slot and offscreen opponent installs have no flight.

All 1,039 application tests, 894 isolated Bun tests, TypeScript, 462 voice checks and the browser build passed. Rules fingerprint `2-1435e67a1a426788`. No database or replay schema change.

## Installing ice and programs

In local Chromium games, installed two pieces of ice over R&D and two programs in the rig. Checked both seats, reduced motion, rapid installs and rejoining. Activated Fermenter during its reveal and watched it leave for the Heap. On simulated phones at 390 × 844, 320 × 568 and 568 × 320, checked scrolling and the appearance of the new card’s counters and actions. An opponent’s offscreen install stays in Recent changes. A hosted program has no rig slot and highlights its host.

[Install tests](tests/engine/serverInstall.test.ts) cover the installed handle, the owner’s previous hand handle, hidden ice after a subsequent rez, a private swap and a program installed after choosing a host. The animation uses the current seat’s board art. An unknown origin gets no trail. Old recordings without install handles still show the board and log.

All 1,037 application tests, 892 isolated Bun tests, TypeScript, 462 voice checks and the browser build passed. Rules fingerprint `2-e7818dcd2194bfb1`. No database or replay schema change.

## Counters and rapid advances

In local Chromium games, played three successive advances and scored Offworld Office via the board. Checked both seats during Seamless Launch, Fermenter gaining a virus counter and a purge removing its last two. Checked reduced motion, rejoining, and simulated touch at 390 × 844 and 568 × 320. A played card that would cover the counter appears as a compact caption.

[Counter tests](tests/ui/boardChanges.test.ts) cover separate balances on two copies, public advancement on a hidden card, agenda counters on scoring and a hosted virus. The popup shows the net change for each counter kind between decisions. Changes on a hosted card or an offscreen card stay in Recent changes. A disappearing card doesn’t show a false loss of its counters.

All 1,034 application tests, TypeScript, 462 voice checks and the browser build passed. Rules fingerprint `2-6cf9b2665caccf4e`. No database or replay schema change.

## Trashing cards

In isolated Chromium and PostgreSQL games, watched both players’ views of a facedown replacement, a paid R&D trash, Fermenter entering the Heap and a remote disappearing. Checked the Nico Campaign lesson, a horizontally scrolled server row, a collapsed Heap and a card tapped after scrolling the rig. Mobile checks used simulated touch.

[Trash tests](tests/engine/decisionMetadata.test.ts) cover private hand handles, hidden replacements, a public trash from R&D, damage and removal from the game. Only the previous board slot or the owner’s hand handle can identify the source card. A deck handle is never included. Recent changes shows only titles available to that seat.

Up to three distinct origins animate per decision. A pile label can appear alone if the source is out of view. The label shows a count increase only if it matches the trash batch. Damage, agenda awards and draws take precedence when they resolve in the same update. Older recordings retain their log captions.

All 1,032 application tests, 889 isolated Bun AI and rules tests, TypeScript, 462 voice checks and the browser build passed. Rules fingerprint `2-6cf9b2665caccf4e`. No database or replay schema change.

## Draws

In isolated Chromium and PostgreSQL games, checked both seats during mandatory and basic draws, Spin Doctor and VRcation. Checked rapid input, rejoining, reduced motion and simulated touch, including 320 × 568 and 568 × 320. The new cards stay playable during the flight. Automatic scrolling settles before the flight begins. The drawing player can inspect each new card in Recent changes even if the hand extends offscreen.

[Draw tests](tests/engine/decisionMetadata.test.ts) cover private handles, a mulligan, simultaneous draws and The Class Act. [Feedback tests](tests/ui/boardChanges.test.ts) check both seats when damage, trashing and drawing leave the hand size unchanged. The owner sees only drawn cards still identifiable in hand at the next decision. The opponent and older recordings receive counts only.

Each update plays at most one flight. Damage and agenda awards take priority. Simultaneous draws favor the viewer’s hand. Up to six cards animate together, with all identifiable draws listed under Recent changes. Offscreen piles have no connecting trail.

Checked full-card layouts for two, four and five cards at six sizes from 320 × 568 to 1440 × 1000, including both players’ mulligans. Titles clear the printed cards and fade on landing. Checked all 563 non-identity titles in Chromium across caption widths of 38–162 pixels. The spread uses one or two rows within the mat. A horizontal shift makes new cards visible in a crowded hand without moving a selected card or a lesson target.

All 1,029 application tests, 886 isolated Bun AI and rules tests, TypeScript, 462 voice checks and the browser build passed. Rules fingerprint `2-242618f748b3199f`. No database or replay schema change.

## Accessing a card

In isolated Chromium and PostgreSQL games, checked the HQ lesson, a remote, Archives steals and three Conduit accesses from R&D. Two consecutive Spin Doctors each triggered a scan. The Runner could inspect or act immediately. The Corp saw no private R&D reveal. Rejoining did not replay the scan. Checked reduced motion, rapid decisions and automatic scrolling at desktop, tablet and phone sizes down to 320 × 568 and 568 × 320. Mobile checks used simulated touch.

[Access tests](tests/engine/decisionMetadata.test.ts) cover duplicate copies, repeated breaches, a different target central, a short hand and privacy. [The Flagship test](tests/engine/expanded.test.ts) checks access counts before and after capture. Archives still resolves uneventful final batches together. Offscreen sources have no beam. Older recordings without access details show the card without the number or animation.

The browser build extracts printed emphasis for 294 faces from the bundled NetrunnerDB snapshot. It requires an exact match to the catalog wording and renders plain text if they differ. The artwork crop accounts for ice having its rules above its illustration.

All 1,027 application tests, 884 isolated Bun AI and rules tests, TypeScript, 462 voice checks and the browser build passed. Rules fingerprint `2-38d046260941d85b`. No database or replay schema change. The Linux production image was not built locally.

## Agenda scoring and theft

In isolated Chromium and PostgreSQL games, followed both seats through Standard wins as Corp and Runner, remote scores and steals, R&D access and multiple steals from Archives. Checked the exact score tray row, compact AP button, immediate card picker and winning agenda thumbnail. Completed both introductory lessons at 1440 × 1000, 768 × 1024, 390 × 844, 734 × 390 and 320 × 568. Checked rapid follow-up input and reduced motion. Rechecked partial breaks on desktop and both phone orientations. Mobile checks used simulated touch.

[Agenda tests](tests/engine/agendas.test.ts) cover duplicate copies, delayed and reduced point values, private R&D declines and the winning Offworld Office. [Change feedback tests](tests/ui/boardChanges.test.ts) separate individual steals from later points in the same update. The latest award animates when multiple awards arrive together. Damage takes precedence over the flight. Older recordings may lack the individual point values.

All 1,025 application tests, TypeScript, 462 voice checks and the production build passed. Rules fingerprint `2-3d42b503adbe2d95`. The database and replay schemas are unchanged.

## Ice reveals and breaks

Played both introductory lessons in Chromium with isolated PostgreSQL games. Checked the plain back for the Runner and striped art for the Corp. In Build your toolkit, used Unity on Whitespace’s second subroutine, then the first. Checked the signal, exact cost, remaining live count, full break and immediate movement at 1280 × 800, 390 × 844 and 734 × 390. Repeated with reduced motion and rapid input. The board accepts the next decision while the first signal is still playing. These checks used simulated touch and desktop input.

[Break tests](tests/engine/selectiveBreak.test.ts) cover duplicate targets, interrupted boosts and breaks, click costs and sources that leave play. [Change feedback tests](tests/ui/boardChanges.test.ts) check both seats after a batch leaves the encounter. Older recordings without target metadata retain their original log captions. An offscreen or absent source has no connecting line. The result in Recent changes remains readable.

All 1,022 application tests, TypeScript, 462 voice checks and the production build passed. Rules fingerprint `2-c92df1fc2f39cbea`. No changes to database or replay schema.

## Independent campaign openings

In Chromium with isolated PostgreSQL games, opened both introductory lessons from their story briefings. Reloaded, left, resumed and won each lesson. Returning preserved the story and selected difficulty. Checked independent play, Hint, the campaign tip switch, retries and resuming a match. Completed both opening Runner chapters using a second connection for the moves and continued the story through the browser. Also checked all five standalone lesson openings. Reviewed the home screen and first briefing at 320 × 568, 568 × 320, 390 × 844, 768 × 1024 and 1240 × 800.

With default opponents and decks, simulated following Hint on every decision for seeds `fresh-campaign-0` through `fresh-campaign-119`. Chapters 1, 2 and 4 yielded 119, 117 and 117 wins respectively, including 111, 107 and 115 mission wins. Median rounds were 2, 4 and 2. The [campaign benchmark](story/benchmark.ts) with `campaign-independent 1` completed 640 matches across 32 routes and two player policies. These are automated playability checks. No first-time players took part.

The [Corp hint regression](tests/ai/missionPolicy.test.ts) checks both the first and second turn of Offworld Office. A [save recovery test](tests/server/recording.test.ts) rebuilds private install timing from earlier inputs. [Network checks](tests/server/networkSolo.test.ts) resume a scripted campaign save and start a fresh independent rematch.

All 1,020 application tests, 92 isolated Bun AI and story tests, TypeScript, 462 voice checks and the build passed. Rules fingerprint `2-cf46c7322ecc4722`. The database and replay schemas are unchanged.

## Teaching hidden cards and rezzing

In Chromium with isolated PostgreSQL games, completed both introductory objectives and reached independent play in the other three lessons. At 320 × 568 all 66 highlighted controls were clickable at their centers before Playwright scrolled or clicked. Checked the Corp discard tray through confirmation and the Runner coach before and after drawing to survive a possible ambush. The [starter game test](tests/story/lessonRemote.test.ts) exchanges a concealed agenda and trap and checks that only the Corp’s advice changes.

Checked both board tours at 320 × 568, 390 × 844, 568 × 320, 768 × 1024 and 1240 × 800, with and without reduced motion. The two views of Whitespace fit clear of the lesson panel. Replaying the example in the field guide, skipping, reloading and restarting the tour left the match revision unchanged. These were automated browser checks without physical devices or first-time players.

All 1,017 application tests, 27 isolated Bun story tests, TypeScript, 462 voice checks and the production build passed. The scripted moves and rules fingerprint `2-b824bd699c826dd6` are unchanged.

## AI choices and card estimates

Compared 280 games with `24e8469` using the [legal deck sampler](fuzz.ts). Played 160 randomly sampled games with Smart timing, 20 with manual timing and payments, and 100 with Architect on both sides. Across 68,668 decisions, the engines produced identical saved inputs, legal menu identities and board frames after excluding the added choice and effect details. Replaying 14 games with reversed menus reproduced their final boards.

For every decision, repeated the policy call and hint with rewritten card, server, subroutine and button labels, inverted prompt presence and an empty log. The selected keys and updated memory matched. All three difficulty levels were sampled. The catalog’s printed card rules remained unchanged for [general value estimates](ai/traits.ts). On the 26,114 Architect decisions, the earlier policy chose a different action in 195 positions given the same starting observations. This comparison does not measure playing strength.

Across all 12 sparring pairings, restored the previous engine’s recordings at midpoint and completion with both semantic inputs and positional keys. Compressed frames including menus grew from 9,243,392 to 9,458,655 bytes for 2,803 frames (+2.33%, about 77 bytes each). No changes to database or replay schema.

In Chromium, completed the five guided openings with an isolated PostgreSQL schema. Browser hints in free play suggested a Conduit run, drawing before a possible ambush and advancing Offworld Office. All 1,016 application tests passed. Bun also passed 877 isolated AI, engine and ruling tests. TypeScript, 462 voice checks and the production build passed. Rules fingerprint `2-b824bd699c826dd6`.

## Engine events and menu choices

Compared 205 games against `768d364`. After 57,840 inputs, all pre-existing fields in 58,045 frames and legal menus matched across both seats and the omniscient perspective. All 109 scripted decisions and 10,052 hard AI choices matched. Restored pending menus at the midpoint and each complete game from the previous recordings. Repeated the check with simulated older saves using only positional keys and raw frames. The replay and database schemas are unchanged.

Verified 379 hits, 406 ordered grip losses and 59 flatlines. Corp views omit private grip handles. Added [damage](tests/ui/damageEvents.test.ts), [access privacy](tests/engine/engine.test.ts) and [restart](tests/server/recording.test.ts) checks. Relabeled menus exercise lesson guidance, access, rez costs and full or partial icebreaking. The AI still uses some card wording and prompts for tactical estimates. The match log still formats prose for search and highlighting.

Compressed frames with menus grew from 148,073,438 to 159,125,051 bytes in this sample, about 190 bytes per frame (+7.46%). Historical frames are left untouched. A resumed live game rebuilds events and menu details from verified inputs.

In Chromium with isolated PostgreSQL schemas, completed all five guided openings and checked play, steal, install and damage animations. Finality showed Strike Fund leaving the grip. The cue survived a speed change and remained readable with reduced motion after rewinding. All 1,007 application tests passed. Bun also passed 868 isolated AI, engine and ruling tests. TypeScript, 462 voice checks and the production build passed. Rules fingerprint `2-6f4fbe63485241e3`.

## Animation speed

In the first Runner lesson on Bun with PostgreSQL and no AI delay override, consecutive solo actions took about 3.0 s on Relaxed, 1.9 s on Steady and 0.6 s on Quick. Shorter pauses apply to intermediate steps. The first AI mulligan took about 0.6 s at each speed. Changing the preference left the opening decision and match revision unchanged.

In Chromium, switched from Steady to Quick during the Corp’s turn, then to Relaxed on the Runner’s turn. The already scheduled move kept its delay. Started a run before Sure Gamble’s 2.81 s animation ended. Cleaver’s install took 988 ms. Checked keyboard selection, reload, a second tab, and the settings layout at 320 × 568, 390 × 844, 568 × 320 and 1240 × 800. Switching on Reduce motion during a score cleared the animation without replaying it later. In Scar Tissue, changing speed during Finality kept the 4.1 s damage cue synchronized with its removal. The loss was legible with motion disabled.

All 1,004 tests, TypeScript, 462 voice checks and the production build passed. The rules fingerprint remains `2-c1de9105a0454689`.

## Beginner lessons

In Chromium with an isolated PostgreSQL test schema, played all five guided openings through their highlighted board and panel controls. Both introductory lessons reached their win screens. The R&D lesson and both starter games reached free play. Checked both board tours at 320 × 568, 390 × 844, 568 × 320, 768 × 1024 and 1240 × 800 with reduced motion. Changing servers and moving between tour pages left the match revision unchanged. Finishing or skipping the tour, reloading and reopening it all preserved the opening decision.

All 1,004 application tests, TypeScript, 462 voice checks and the production build passed. The lesson scripts keep the same deals and actions, with new coaching text shared by the campaign. The rules fingerprint remains `2-c1de9105a0454689`.

## Bun-only server

On macOS arm64, all 1,004 tests passed with PostgreSQL. TypeScript, the 462 voice checks and the production build passed. Two overlapping [private discard tests](tests/server/recording.test.ts) now form one regression. It checks both seats before and after restarts, submits the original pending choice and checks replay privacy. The rules fingerprint remains `2-c1de9105a0454689`. Database and replay formats are unchanged.

In a staged release with development dependencies pruned, all 55 server tests passed with npm `ws` available only to the Node test clients. Bun passed 16 isolated server tests. With Node absent from PATH, Bun initialized the schema in a fresh PostgreSQL 14 database under a non-admin database owner, published byte-verified bundles, and started two public-mode replicas under a restricted login. Both passed the Bun health probe. Initialization also succeeded with both replicas running. The test database had the [documented restrictions on PUBLIC grants](SECURITY.md#database-permissions).

The [production build](deploy/Dockerfile) checks that neither a Node command nor npm `ws` is available to the server. [CI](../.github/workflows/production.yml) exercises the initializer and replicas in read-only containers before publishing. The Linux image and standalone systemd unit were not started locally. See the [init container change](README.md#building-and-running-the-production-image) before deploying.

## Simultaneous abilities

Reviewed all 613 cards. Across 395 cards there are 530 reaction entries, counting each `on` hook and each self-trigger on install, rez, score, steal, trash, access, empty or encounter. Of those, 249 entries on 199 cards have [ordering hints](engine/cards/README.md#simultaneous-abilities) the resolver can use. Many depend on the public board. Unclassified combinations still ask. Damage prevention and the ice's own encounter interrupt retain their separate timing.

The [score](tests/engine/scoreOrder.test.ts), [Corp](tests/engine/corpOrder.test.ts) and [Runner](tests/engine/runnerOrder.test.ts) regressions cover Dividends, optional recovery, changing targets, hidden cards, thresholds, payouts and nested draws. In Chromium with a temporary position on the Bun test server, scoring Project Ingatan at three advancements opened Precision Design's Archives picker directly. At phone width, one click returned Myōshu to HQ. The picker also offered Decline.

In 1,200 [sampled games](fuzz.ts) starting at seed 1, Smart handled 1,300 of 3,570 ordering decisions automatically (36%). This measures individual picks, including multiple picks within one group. Reversing the candidate list for Smart tie-breaks preserved both seats, complete boards and legal menus after all 216,624 inputs. This comparison excluded log text, log counts and the ordered resource receipts. The sampler reconciled resource totals separately. The comparison retains the policy of resolving mandatory changes before an independent choice. It does not exhaust every order or measure how often people see these prompts.

All 1,005 application tests passed. Bun also passed 866 isolated AI, engine and ruling tests. TypeScript, the 462 voice checks and the production build passed. The rules fingerprint is `2-c1de9105a0454689`. Replayed 42,742 decisions in 240 sampled games from `0412bc0` against the new engine with identical frames and pending menus. Existing open menus are preserved. An older engine cannot replay new automatic ordering entries.

## Live changes and history

All 991 tests, TypeScript, the 462 voice checks and the production build passed. The [readout tests](tests/ui/changeSummary.test.ts) check that a draw cannot inherit an earlier credit gain and that a tag payment and its refund stay together. The rules fingerprint is unchanged.

In Chromium, Sure Gamble returned to **Recent changes** without moving the button or losing keyboard focus. Both amounts and the card remained available there. Checked expiry with reduced motion, reload, rewind, repeated Drago Ivanov activations, tag removal and Hedge Fund in paused replay. Checked layouts from 320 × 568 to 1240 × 800, including 568 × 320 landscape and 768 × 1024 portrait.

## Bun game server

On macOS arm64, all 990 tests passed with Node 22.23.0 driving Bun 1.4.4 servers against PostgreSQL. All 56 server tests also passed with release numbering enabled. Bun ran 852 AI, engine and ruling tests and 16 in-process server tests with file isolation. TypeScript, 462 voice checks and the production build passed. The rules fingerprint remains `2-24184697fe659b2e`.

At migration time, a private discard survived a Node → Bun → Node handoff. Both seats kept their correct views. Browser checks covered guest play, account claim and sign-in, campaign, puzzles, skirmish and replay. The local launcher served the built assets and kept an idle WebSocket open through two heartbeats.

The [release workflow](../.github/workflows/production.yml) checks the packaged Linux runtime, native WebSockets and two read-only replicas using a restricted database login before publishing. No local Linux Docker daemon was available. That local check did not exercise the Linux image or the live deployment.

## Following a play

Node 22.22.2 passed 989 tests with PostgreSQL, TypeScript, the 462 campaign clip checks and the production build. The rules fingerprint is `2-24184697fe659b2e`. The restarted local server passed its health check and served the built page, script, stylesheet and manifest byte for byte. Replay schema 2 and the database schema are unchanged. Saves still verify the balances and legal choices. Display-only changes are excluded from that comparison. A restart regression resumes a recording without resource metadata and checks that a rewind vote cannot present the same payment as a second move.

| What changes | Feedback and source of information |
| --- | --- |
| Either credit pool, credits held on a card, bad publicity credits for a run, Runner tags | [Signed engine changes](engine/resources.ts) retain the cost, gain, refund or expiry and the seat-visible card or action. Names stay private during interrupted costs. Changes follow nested abilities across decisions. |
| Damage and loss of cards from the grip | The damage cue shows resolved hits, the source when disclosed, losses and core damage. Recent changes retains a line per hit. |
| Plays, draws, discards, reveals, trashes, removals, steals and scores | New events from this seat and changes in actual pile sizes and points. An event or operation flashes only on a confirmed play. Points gained later don't flash the last agenda in the score area. |
| Installs, moves, ice order, hosting, rez, derez, flips, strength, counters and changed advancement requirements | Highlights on the visible card, host or server. Up to six departing installed cards briefly collapse in place. A secret destination stays secret. |
| Run progress, redirects, encounters, subroutines and accesses | Run path, encounter cue, changed ice and server, plus visible break and resolution messages. |
| Turn, clicks, memory, hand limit, bad publicity, score goal and mission progress | Changed indicators highlight in place. Routine clicks and priority passes need no extra message. |

[Board changes](ui/table/boardChanges.ts) use only the current perspective. The resource list preserves the order of payments and gains, combining consecutive same-direction amounts from one account. Other outcomes are grouped with their decision. The summaries omit intermediate timing. Unlogged intermediate effects outside credits and tags can disappear between frames. Older tapes and missed updates can leave an unexplained balance change. The UI labels that difference without guessing the source. Reloading starts a fresh recent history, and replay shows a single step.

Compared both seats, complete boards, menus and recorded inputs against `a363979` after excluding the new resource field. No differences in 117,912 decisions across 320 Smart games and 100 games with manual priority and funding. The [sampler](fuzz.ts) now reconciles all four balances after every input. In 6,400 seeded games, 1,327,587 decisions and 320 replays, all 388,915 resource changes reconciled and had a named source in the complete view. This does not prove every label is correct. [Targeted tests](tests/engine/resourceChanges.test.ts) check split payments, prevention, refunds, run taxes, expiry and interrupted access and rez costs. The prevention test uses a stand-in ability.

```sh
node --experimental-strip-types fuzz.ts 1000 1
WINDOWS=1 MANUAL=1 node --experimental-strip-types fuzz.ts 400 57001
node --experimental-strip-types fuzz.ts 5000 95000
```

In Chromium, played Wet Paint and Geometric Series using a second connection. Checked Sure Gamble, repeated Drago Ivanov uses, Charlotte Caçador, Unleash, inspecting a linked source, rewind, reload and reduced motion. Checked 320 × 568, 390 × 844, 568 × 320, 768 × 1024, 1090 × 660 and 1240 × 800. Also replayed the damage puzzles, a lesson, its result and perspective changes. No physical-device or Safari checks in this pass.

## Damage feedback

Node 22.22.2 passed all 972 tests with PostgreSQL. TypeScript, 462 voice checks and the production build passed. The rules fingerprint and replay format are unchanged. Verified the restarted local server’s page, bundles and manifest against the build.

Played Scar Tissue and Impulse Control in Chromium using a second connection to send moves. Checked prevention, core damage, three rapid steals, flatline, rewind, reloading and reduced motion. After correcting how the board measures moving cards, all three losses animated from the grip and the remaining cards stayed on screen. Tested the full result overlay using the puzzle’s lethal frame and simulated a damage event that opens a card picker. Checked the picker at five sizes including 320 × 568 and 568 × 320. Verified that intentional hover still works in the deck inspector and on the result.

This build used the visible log lines and flatline details to identify damage. The current build uses [engine events](#engine-events-and-menu-choices). An undisclosed source stays unnamed. Large groups may be abbreviated in the transient summary. The match log retains individual entries. A lethal hit ends the game before trashing the remaining grip.

## Private R&D and stack counts

Node 22.22.2 passed all 969 tests with PostgreSQL. TypeScript, voice checks and the production build passed. The rules fingerprint is unchanged. Checked the restarted local server and compared the page, bundles and manifest with the build.

Compared the inferred counts for both seats with the actual piles at 75,256 decisions in 400 sampled games, seeds 701–1100. All counts matched. Targeted tests cover stolen agendas, hosted programs, set-aside cards, returns, revealed access cards, incomplete information and multiplayer privacy. In Chromium checked inspection on both sides, hover previews, opening a card, updates during play and the separate ice and root view. Checked five viewport sizes from 320 × 568 to 1280 × 800, including short landscape.

## AI, campaign, account flows and build history

Node 22.22.2 passed all 965 tests with PostgreSQL and a numbered build. No skips. TypeScript, the 462 campaign clips and the production build passed. Rules fingerprint `2-94f99941cbe6f006` and replay schema 2 are unchanged. The restarted local server passed its health check and served the built page, script, stylesheet and manifest byte for byte.

Compared both seats with `56b8aa5` on 400 legal random deck pairs at each difficulty, seeds 5251–5650. All 277,695 moves, updated bot memories, hints, scores and explanations matched. All 60 replays with reversed menus matched. The [AI guide](AI.md) has the comparison command. A separate check across 534 constructed and campaign games matched all 487,631 Corp action scores and explanations. These checks measure preservation of previous play. They do not estimate strategic strength.

All 838 generated chapter variants matched the previous scripts. Compared 31 campaign and 39 workshop/skirmish interaction states in Chromium with scripted callbacks, plus 180 account form and profile renderings. Also tested a live local game in a disposable PostgreSQL schema, including guest transfer, synced progress, sign-out, sign-in, skirmish resumption, puzzle launch and lesson replay. A second connection played the lesson moves.

Tested the changelog using two overlapping local replicas with separate build numbers and authenticated sockets. Restarts preserved the original timestamp. In Chromium a backend-only restart updated the open tab without a refresh prompt. Simulated a changed browser fingerprint to check manual refresh, and checked notes, history, read state and navigation at 15 viewport sizes from 320 × 568 to 1280 × 800, including landscape. This pass did not exercise a production rollout or physical devices.

## Engine and application refactor

Node 22.22.2 passed all 964 tests with PostgreSQL and no skips. TypeScript, 462 voice checks and the production build passed. The build covered 859 gameplay rulings with five non-gameplay exceptions. Restarted the local server and compared its script, stylesheet and manifest with the build. Rules fingerprint `2-94f99941cbe6f006`. The database and replay formats are unchanged.

Compared the new engine with `f235f93` on the same decks, seeds and moves. All pending rule choices, recorded inputs and board views matched across 290,432 decisions in 1,000 games. These included 500 Smart games, 200 with manual priority and funding, and 300 with two hard bots. All 50 reversed-menu replays matched. A historical match that used a corrected interaction may still diverge. See the [card audit](CARD_AUDIT.md) for the targeted regressions and commands.

In an isolated PostgreSQL schema and Chromium, checked menu navigation, campaign progress and settings across reloads, puzzle launch, skirmish resumption, guest transfer, account sync, logout and login. Played the lesson moves through a second connection to exercise the result screen. Checked the final board, replay navigation, switching perspectives and leaving the table during playback. No physical-device checks in this pass.

## Outcome tests and responsive play

All 960 tests passed with PostgreSQL. TypeScript, 462 voice checks and the production build passed. The local server returned the updated script, stylesheet and manifest byte for byte. Rules fingerprint `2-638031e38550b055`. See the [card audit](CARD_AUDIT.md) for the 247 individual omission checks and randomized replay results.

Inspected the original layouts, prototyped changes and exercised the revised screens using touch in Chromium. The core matrix covered 16 windows from 320 × 568 and 568 × 320 to 1440 × 900, including 390 × 844, 540 × 720, 844 × 390, 932 × 430, 768 × 1024, 820 × 1180, 853 × 1280 and 1024 × 768. Additional table checks included 744 × 1133, 834 × 1194, 1366 × 1024 and 1920 × 1080. Emulated cutouts and two display segments in both orientations, including 740 × 760 with a 20-pixel hinge. Physical devices, Safari and on-screen keyboards remain unverified.

- Played the first Runner and Corp lessons through victory. Rotated from tablet to short landscape before selecting and scoring Offworld Office. Checked opening hands, server targeting, adding ice, the optional trash picker, hand selection across rotation, rewind, the match log and replay. Solved Pressure Test by breaking only the two end-the-run subroutines. Repeated the payment in tabletop posture and checked that the remaining subroutine gave one tag.
- Checked home, account and settings dialogs, the field guide, puzzle browser, both skirmish modes, multiplayer and populated history. In the deck workshop checked search, adding and removing cards, validation, separate deck and catalog scroll positions and the import dialog.
- Checked 372 opening and closing campaign lines on the default story path at seven sizes. Continue stayed visible in all 2,604 checks. Inspected the ten briefings, five choices, journal and ending. Long lines can scroll above the controls. Tight layouts keep the previous line in the journal.

## Campaign home page

Checked the title, story teaser and navigation in Chromium at 1440 × 900 and 390 × 844 after removing the chapter and voice label. Settings still identifies the generated voices. TypeScript, voice checks and the production build passed.

## Engine and card interactions

All 820 tests passed with PostgreSQL, including 65 new cases. TypeScript, the 462 voice checks and the production build passed. Rules fingerprint `2-b88729111f895044`. The [audit](CARD_AUDIT.md) records the sources, per-card results and seeds. Across 6,250 sampled games the engine completed 1,727,145 decisions and 312 replays with reordered menus. No invariant or replay failures remained. The restarted local server passed its health check and served the rebuilt script, stylesheet and manifest byte for byte.

## End-of-turn discards and Expert puzzles

All 755 tests passed with PostgreSQL. TypeScript, all 462 voice checks and the production build passed. The rules fingerprint is `2-e11b464812db9955`. The local server returned the rebuilt script, stylesheet and manifest byte for byte.

Compared a fanned hand with an unfolded selection before implementing the discard tray. In Chromium, checked seven- and eight-card hands from both seats, inspecting and changing marks, clearing with Escape, touch, partial saved selections and the cue for a scoreable agenda. Checked widths from 320 to 1440 pixels. A separate multiplayer test confirms that a batch advances one revision, hides the Corp’s choices from the Runner and survives restart and private replay. Rules tests cover duplicate copies, invalid picks, core damage, Mercia’s install before discard and Stoneship Chart Room after discard.

All six [Expert puzzles](PUZZLES.md) reached the solved screen through the board in Chromium with default timing on disposable servers. Engine tests play the lines and plausible mistakes against Architect. The library filter, incremental solution reveal, card inspection and returning to the same step were checked separately. A regression also verifies that a fourth power counter from a charge pays out Environmental Testing in time to steal Bellona.

## Selecting subroutines

All 736 tests passed with PostgreSQL. TypeScript, the 462 campaign voice checks and the production build passed. Rules fingerprint `2-ff29f957cc62cc95`.

A separate picker and selectable encounter rows were mocked up before implementation. The inline version keeps the ice in view and shows the cost before payment. Chromium checks covered playing Pressure Test with the one-click full break, manual boosts and individual breaks, and solving it with a two-row selection. Checked touch at 320 × 568, the layout at 390 × 844, keyboard selection, cancellation, paying from the rig or panel and stepping back. Desktop encounters with one, two and three offers kept the target rows in place. Revolver's counter and trash choices stayed separate.

Engine and storage tests cover duplicate text, insufficient funds, printed subroutine limits, click and counter costs, Boomerang's delayed return, mixed payments, reactions during boosts and breaks, invalid selections, resuming an earlier encounter, replay privacy and choosing a different line after rewind. The local server returned the rebuilt script, stylesheet and manifest byte for byte.

## Puzzle navigation

Reproduced a blank screen on leaving the puzzle library in Chromium with scroll promises enabled. React tried to call the result of `window.scrollTo()` as a cleanup function. Refreshing reopened the saved table. The layout effect now discards the return value.

Checked Chromium 149 with and without `--enable-experimental-web-platform-features` to exercise both native return values. In both runs, a guest left the library, opened a Corp puzzle, played from Archives, switched to a Runner puzzle and resumed the Corp position at the saved revision without a reload or JavaScript error. TypeScript, the voice checks and the build passed. The local server returned the new page and fingerprinted script byte for byte.

## One-turn puzzles

All 729 tests passed with PostgreSQL. TypeScript, all 462 campaign voice checks and the production build passed. Rules fingerprint `2-cce251803c99d4fa`. The new cases play all ten published lines against Architect, exercise alternate routes and failed attempts, and check privacy, restart, stale decisions, undo across an AI response and saved completion.

All ten [puzzles](PUZZLES.md) were solved through the board in Chromium on disposable servers. Checks included individual subroutine selection, an alternate scoring trigger order, playing from Archives, previewing and inspecting named cards inside the hints dialog, replay, stepping back after a solve and restarting after a missed goal. Layouts were checked from 320 to 1600 pixels wide. The local server returned the rebuilt script, stylesheet and manifest byte for byte. The production image definition includes the puzzle sources. No image was published or deployed.

## Architect Corp and revised sparring decks

All 717 tests passed with PostgreSQL, including 11 new Corp decision cases and legality checks in Core Sets, Startup and Standard. One recovery test raced the bot's mulligan during a parallel benchmark. The test now waits for the Corp decision before submitting a revision-stamped concession. TypeScript, all 462 campaign voice checks and the production build passed. The rules fingerprint stayed at `2-6c9c4c2222036665`.

The [Corp policy study](SPARRING.md) compared original and revised play on the same 18,000 deals before deck selection. All 18,000 games on the selected lists finished normally on fresh deals. Corp won 51.0% across 12 pairings. The revised lists replace two N-Pots in NBN and one in Jinteki with Flyswatter.

## Architect Runner and matchup review

All 706 PostgreSQL-backed suite tests passed, including five new decisions exercised through the rules engine. TypeScript, the production build and all 462 voice checks passed. The rules fingerprint stayed at `2-6c9c4c2222036665`. The [fixed-deck comparison and subsequent tuning trials](SPARRING.md) found that stronger Runner play removed the original Corp edge in both target matchups. All seven sparring lists remain unchanged.

## Ban lists and faction sparring

All 701 tests passed with PostgreSQL, including Google sign-in, stale multiplayer decks, format limits, and AI decisions. A clean install from the lockfile reproduced the local `jose` 6.2.17 dependency. TypeScript, the 462 voice checks and the production build passed. The rules fingerprint stayed at `2-6c9c4c2222036665`.

Chromium checks on an isolated server covered selecting all 12 matchups, inspecting the guide, opening-hand advice, copying and repairing a deck, and seating faction decks in Core Sets, Startup and Standard. Layouts were checked at widths from 320 to 1,280 pixels. The local server delivered the rebuilt assets and listed all seven new decks. See [the release matchups and AI comparisons](SPARRING.md) and [format sources](FORMATS.md).

## Hosting and player privacy

The rules fingerprint stayed at `2-6c9c4c2222036665`. TypeScript, the production build, all 462 voice checks and all 673 tests passed with PostgreSQL. The npm registry audit reported no known vulnerabilities in the locked dependencies. Regression checks cover sign-in and session revocation, request origins, private seats and replays, hidden card identifiers, asset access and hosting limits.

On loopback, nginx passed its configuration check and served a temporary HTTPS site. A signed-in player connected over WSS and started a match with Node permissions enabled. A separate database check confirmed that the public server could run with a non-owner login and refused a superuser. Chromium checks covered the sign-in screen, closed enrollment, gameplay, card previews, the rulebook and campaign audio.

The local game restarted with a clean environment and restricted filesystem access. It listened on IPv4 loopback and served the rebuilt script, stylesheet and manifest byte for byte. The Linux service unit, external firewall, live certificate renewal and resistance to sustained hostile traffic remain unverified. See the [hosting guide](SECURITY.md) before exposing a server.

## On-board install labels

The rules fingerprint stayed at `2-6c9c4c2222036665`. TypeScript, the production build and all 660 tests passed. The local server returned the updated assets byte for byte. Isolated Chromium checks covered both trash targets, required replacements, fixed destinations, dragging, touch, keyboard and cancellation. The labels and an 18-credit price fit at six widths from 320 to 1440 pixels. After inspecting an eligible card, the Review button was fully visible at 320 × 568 and 320 × 610.

## Corp installs in the root and at fixed destinations

Build `2-6c9c4c2222036665` passed TypeScript, the production build and all 660 tests with PostgreSQL. The local server returned the built script, stylesheet and manifest byte for byte.

In desktop and phone Chromium sessions on a disposable server, A Teia installed Anoetic Void alongside Nico Campaign and Manegarm Skunkworks without another prompt. Enabling review let the Corp remove just Manegarm. Canceling and reopening cleared that selection. An ordinary Offworld Office installation required replacing Nico and let the Corp trash Manegarm in the same step. The Runner saw no hidden titles. The private history and the board after a restart matched the choices.

Rules tests cover mandatory region replacements, nested installs, invalid selections, previous ice recordings, and keeping or trashing Brân 1.0 during its own subroutine. In a separate Chromium fixture the placement hint changed with the selection, including in a 568 × 320 landscape layout. Board checks included clicks, drops, keyboard, touch and two-digit prices. The picker was also checked with hosted cards, duplicates and long lists.

## Installing ice on a defended server

Build `2-42033f767dbb37ec` passed TypeScript, the production build and all 656 tests with PostgreSQL. The local server returned the built script, stylesheet and manifest byte for byte.

In Chromium on a temporary server, clicking Palisade added Whitespace outside it for 1 credit. Canceling the next install spent nothing. Confirming it moved only Palisade to Archives and installed Diviner outside Whitespace for 1 credit. The Runner saw no private titles. The match resumed after a restart. Separate desktop and phone checks covered both drop targets, keyboard and touch input, mandatory trashing and a 25-layer picker.

Tests compare planned and manual installs, including duplicate ice, hosted cards, restricted credits, discounts and invalid selections. A PostgreSQL test rewinds a keep-all install and replaces it with a different choice. The active board refreshes its install hints after replay verification while recorded frames stay unchanged. Read-only replay reproduced all 51 decisions of a completed chapter 4 match. At decision 48, three defended servers gained install controls, and an in-memory install kept the first layer and added the second.

## The table and the third edition of Second Shift

Build `2-b1273031b4a0605b` passed TypeScript, the production build and all 650 tests using PostgreSQL. A read-only check replayed the current chapter 4 game through 30 decisions. The new facedown indicator is display data. Older frames retain their original appearance until a new decision produces a fresh view.

Two Chromium clients played against a temporary PostgreSQL schema. The Corp requested a rewind, the Runner saw a discard count without the private card name, both players could chat, and approval returned to the discard decision. Isolated checks also covered decline, cancellation, revisions after branching and a 1,214-decision timeline.

Both the Corp and Runner tutorials were played through on desktop and phone layouts. Board checks covered six layers of ice, upgrades, hand and rig targets, scored abilities, counters and limited space at either seat. Very tall ice stacks scroll to the active ice. The player panels prioritize available plays and counters when they can’t fit every scored card.

Chromium checks sampled the card and inspect button together during animation and tested the pointer path between them, keyboard focus, dragging and compact card lists. Touch checks used an emulated coarse pointer.

In edition `second-shift.3` all 462 spoken cues were served byte for byte, including 62 newly recorded performances. Checks used provider transcripts and a separate offline transcription of the new MP3s. The scene navigation buttons remained visible over 449 distinct transitions on four phone sizes down to 320 × 568. No first-time listener study was conducted.

## Second Shift, second edition

The production build and type check passed. All 648 tests passed with PostgreSQL, including the 32 story routes, 16 epilogue variants and both transfer missions after a flatline. The match rules fingerprint is unchanged at `2-af21e15f831a56f9`. All 447 distinct spoken cues have local audio. The running server returned the updated script bundle, stylesheet and shortened chapter 1 clip byte for byte.

In a standalone Chromium fixture, the primary button stayed visible over 435 distinct scene transitions at 390 × 844, 360 × 720, 375 × 667 and 320 × 568. Checks included the journal’s character reveals, first attempts and retries, and the previous edition’s deck and difficulty preferences. Auto timing used simulated audio completion. These checks don’t measure how easily a new player follows the story.

## Opponent decisions and tag attribution

Build `2-af21e15f831a56f9` passed TypeScript, all 647 tests and the production build. A read-only replay of an active campaign match reproduced every board through 43 decisions, including Ping giving a tag and B-1001 removing it to end the run. The Runner’s clicks and credits stayed unchanged. Tests also cover Valentina on both turns, Oracle Thinktank in the Runner’s score area and reactions to the additional rez costs on Piranhas and Valentão. These corrections can affect older histories if the original engine resolved those interactions differently.

Chromium checks at 1440 × 900, 390 × 844 and 760 × 415 verified that the panel stays mounted as a Corp turn moves between actions and private selections. Public ice details, reduced motion, reconnection, retry and replay were checked. The match log highlights both tag gains and removals and links visible sources to card previews. Historical entries with no source keep neutral wording.

## On-card counters

TypeScript, all 642 tests and the production build passed. The rules fingerprint remains `2-99104e767cd4c66f`. New cases exercise advancement on a hidden agenda, strength and public counters after derezzing Echo, bad publicity and selecting between copies of Audrey v2.

Chromium checks used a read-only Runner view at 1440 × 900, 390 × 844 and 780 × 500. Hover, touch inspection and the details dialog showed the same live values. Reduced motion disabled the count animation. Separate layouts exercised multiple counters on rotated ice, action and inspect controls, stacked ice, hidden cards, and an open preview during a count change.

## npm registry install

Build `2-99104e767cd4c66f` was rebuilt in a separate directory with the tracked game files, card library, rules references and a fresh install from the npm registry. On Node 22.22.2 and npm 10.9.7, `npm run check` verified the TypeScript and all 451 campaign clips. All 638 tests passed with none skipped. Database tests used disposable PostgreSQL schemas.

`npm run build` found 613 cards and 864 rulings. Passing tests cover 859 rulings, five have documented exclusions and none are unaccounted for. The generated JavaScript, CSS, manifest and rulings index matched the previous build byte for byte.

## One-time save conversion

For one earlier save, a local copy of its original engine reproduced every recorded frame on both branches. Its timing decisions were used to convert the moves to replay schema 2. All 158 boards and button positions agreed, including hidden cards and deck order. The current engine supplied additional display details. A private backup preceded the database transaction. After restart, the server accepted the next move on a temporary copy. The live game stayed at the same decision. This conversion required the original engine and does not change the server’s recovery policy for other saves.

## Historical results

The remaining sections describe earlier runs, including installation from bundled npm archives and recovery methods used at the time. See the [game README](README.md) for current setup instructions.

## Card cycles and saved choices

Build `2-99104e767cd4c66f` passed all 638 tests, TypeScript, the 451-clip voice check and the production build. All 613 catalog IDs are registered by cycle and type. Of 864 ruling records, 859 link to passing cases and five have explicit exclusions. An offline install with an empty npm cache and only the files staged for Git produced an identical browser bundle and manifest.

The current engine matched the previous release on all 65,318 frames in 310 seeded games. Recording and restoring the same games from JSON inputs also reproduced all frames. A separate run across the 92 legal built-in deck pairings replayed 22,183 moves with the pending menus reversed. PostgreSQL tests covered renamed and reordered buttons across restart, incompatible intermediate boards and rewind. The server no longer loads an archived engine.

The random sampler found two indistinguishable boosts on Pressure Spike. A regression covers the normal +3 and the once-per-run +9 when Threat 4 is active. After the fix, the following runs completed 900 matches and 329,838 decisions with zero errors. Each run observed 611 card IDs as identities, choices or focused cards. All 45 complete replays with reversed menus matched the final frame. These samples do not cover every combination.

```sh
node --experimental-strip-types fuzz.ts 500 30014
WINDOWS=1 MANUAL=1 node --experimental-strip-types fuzz.ts 400 57001
```

## Smart timing and code reorganization

Build `1-007b4518668625c9` passed type checking, all 626 tests and the production build. All 870 links from ruling records to passing assertions resolve to files in the new test tree.

A sweep of all 613 definitions exercised 313 distinct sources of regular priority choices in synthetic game states. These include 65 Runner and 22 Corp paid ability cards, 188 cards that can be rezzed, 59 scoreable agendas and 8 pieces of ice with Runner break abilities. Categories overlap. Access decisions, prevention and triggered effects have separate prompts.

In a comparison with `1-a6d5b4b1d8661cad`, the Runner used Cleaver on two rezzed Palisades protecting R&D and declined other plays. Each row adds one card. Counts include that player's paid windows and exclude the separate jack-out and access choices.

| Additional card | Previous prompts | New prompts |
| --- | ---: | ---: |
| None | 2 | 2 |
| Audrey v2 | 11 | 2 |
| Hyperbaric | 11 | 2 |
| Leech | 4 | 2 |
| Coalescence | 11 | 2 |
| Flip Switch | 11 | 2 |
| Self-modifying Code | 11 | 5 |
| Spin Doctor (Corp) | 9 | 1 |

The [priority](tests/engine/priority.test.ts), [Runner](tests/engine/runnerTiming.test.ts) and [Corp](tests/engine/corpTiming.test.ts) suites cover manual overrides, pre-encounter decisions, fresh tags, hidden cards and combinations that still matter after a full break. Smart estimates access costs and leaves some unusual plays to manual timing.

After the timing changes, the engine produced identical seat views, full views and undo eligibility before and after reorganization for all 65,318 frames across 310 seeded games. The AI retained the same decisions, hints and memory on 62,118 decisions across 300 games. The built stylesheet was byte-identical. Browser checks used engine snapshots over simulated connections to complete both guided matches and adjust Timing on desktop and touch. PostgreSQL integration tests exercised replay, rewind and archived engine recovery.

## Second Shift

Edition `second-shift.1` passed type checking, the production build and all 580 tests. Each of the 32 routes has the same deck pairings, levels and engine objectives as its predecessor. The independent campaign save records the actual result of each victory. Chapters 7 and 9 have separate scenes if the crew member opposing the player flatlines. A practice win cannot change the campaign journal. Earlier matches, including unfinished guided missions, stay available in free play under their original titles.

Chromium playthroughs reached both endings. They covered 366 dialogue steps on the erasure route at 1440 × 900 and 359 on the commission route at 390 × 844, with desktop matches on both routes. The chapter 7 injury occurred in live play. A restored chapter 9 flatline from an earlier playthrough exercised the other injury scene at both sizes. The result, reloaded scene and journal agreed. Browser checks included speaking roles, playback labels, the journal, choices after reload and separation from a previous campaign profile. These checks do not measure player comprehension or playtime.

The cel-style edition keeps the same saves and dialogue steps. The cover, 14 scene illustrations and five portraits total 5.1 MB in WebP. Chromium checks covered the scene crops at 375 × 667, 390 × 844, 834 × 1112, 1280 × 720, 1440 × 900 and 2560 × 1080. On both chapter 8 routes, Luz’s portrait changes after the match. Earlier journal entries retain the waveform. The running server delivered the production scripts, stylesheet and all 20 images byte for byte.

See the [cover](design/cel-home.jpg), [phone dialogue](design/cel-ambulance-phone.jpg), [view inside the ice](design/cel-ice.jpg), [bus stop poster](design/cel-poster.jpg) and [street in the storm](design/cel-street.jpg).

### Animated scenes and guided controls

The updated edition passed type checking, all 580 tests and the production build. Chromium rendered motion in all 14 scenes at 1440 × 900 and 390 × 844. Checks included pausing for the journal, reduced motion, WebGL context loss and recovery, and continuing without WebGL. Characters update at about 12 poses per second. Across 600 browser animation frames sampled during four scenes, the longest interval was 10.4 ms. This measures browser scheduling on one machine after loading, not GPU presentation time or performance on a physical phone.

The five standalone lessons and the three guided campaign encounters were checked through victory or a move in free play. Browser walkthroughs covered touch, keyboard, manual card confirmation, inspection, reload, rewind and free play. A separate fresh-profile replay followed the highlights through chapters 1–4, including two retries and a turn in free play. This replay stopped before chapter 5.

Watch [the ambulance and the ice](design/second-shift-motion.mp4) or [installing ice and an agenda as the Corp](design/guided-corp.mp4).

### Table controls

The updated client passed type checking, all 583 tests and the production build. Three new tests check independent copies of Petty Cash in HQ and Archives, competing ways to use an agenda, and ordering Nico Campaign triggers. The local server delivered the rebuilt script and stylesheet byte for byte.

Chromium replays reached both endings. Across two successive builds, the browser found controls for all 4,937 legal options sampled in 939 unguided decisions. Neither run found a move duplicated between the board and default command panel. Separate checks covered all five lessons with one-click actions enabled and disabled, hints, keyboard navigation across six servers, and multiplayer rewind and chat. The replay exposed overlapping ice. After the fix, selecting Brân 1.0 and rezzing inner ice succeeded with clicks or taps at the center of each card. These runs sample game states and use emulated touch.

See [the Runner’s turn](design/board-runner.jpg) and [a Corp rez decision on a phone](design/board-ice-phone.jpg).

### Full games, central servers and voices

Chapters 8 and 9 use an ordinary deal on all 32 routes. The [comparison](story/RULES.md#testing) counts agenda victories separately from story objectives, flatlines and an exhausted R&D. Four seeded Chromium runs on desktop and phone covered both chapter 8 opponents and chapter 9. They used board controls for the briefing and mulligan and sent legal moves from the seat view to finish each match. All four reached an agenda victory and continued to the correct aftermath. The seeds were chosen to check victories. Win rates come from the separate campaign benchmark.

The board follows [Null Signal’s Corp setup](https://nullsignal.games/l2p-decks-corp/). Checks covered the reversed view from the Runner’s seat, pile counts, keyboard navigation, remote placement, runs and installs. No engine or replay format change was required.

The production build, type check, voice coverage check and 589 tests passed. All 451 audio files decoded and were served byte for byte, including a successful two-byte range request. Chromium checks exercised cancellation, mute, automatic advance, missing audio, modal pause and journal replay. Speech quality checks used automated transcription. [Preview the opening](design/second-shift-voices.mp4).

### Archives and player accounts

Release `last-address/1-42074325438970e4` passed type checking, all 588 tests and the production build. The PostgreSQL driver installed offline from included archives with an empty npm cache. The database integration tests use isolated schemas and run in `npm test`. Building the rules catalog needs no database.

The local cutover imported 3 matches, 141 frames, 64 indexed decisions and 87 receipts. No rooms were open. The importer compared each returned row with its source. Replaying each match in its pinned engine reproduced every stored frame. A fresh SQLite snapshot and a PostgreSQL dump were retained privately. The dump passed a full read with `pg_restore`. The live client connected as a guest and opened the registration form and campaign.

Isolated account checks covered guest seat transfer, revocation, restart, two-device sync, conflicting edits, password rotation, recovery and sign-out. Browser checks covered recovery key display under storage pressure and long usernames on small screens. Archives checks used real engine views for Petty Cash and a synthetic Heap selection. Tests covered identical copies in different zones, hidden cards, keyboard and touch controls, inspection, hints and the separate server targets for runs and installs.

See [Archives on a phone](design/archives.jpg) and [account creation](design/create-account.png).

## The Last Address · previous campaign measurements

Release `last-address/1-845ce5ed7388af41` passed type checking, all 578 tests and the production build. Run the commands in this document inside `game`.

Story edition `last-address.4` keeps the same match setups and choice values on all 32 routes. A Chromium walkthrough advanced through 259 dialogue and narration steps on the renewal route at 1440 × 900 and 258 on the closure route at 390 × 844. Both played their matches at desktop size, retried losses and reached the expected ending. An older save resumed at the start of its current scene, keeping the chapter and choices. Reloading after advancing restored the new reading position. See the [dialogue view](design/story-scene.jpg) and [phone recap](design/story-recap.jpg). These automated checks assess continuity and layout. Player comprehension has yet to be tested.

Automated Chromium play reached both endings across two complete campaigns with opposite choices. The player followed the guided openings, then an Architect policy took over. The test allowed retries with an easier opponent. The [historical campaign walkthrough](https://github.com/PenguinToast/trace-seven/blob/e821058338276c2170e1a53edad16ed23b683015/game/design/campaign.py) used a disposable server.

All five lessons ran at 1440 × 900, 1250 × 700 and 390 × 844. Across 180 scripted player steps, the instruction and action fit on screen and the action received keyboard focus. Checks also covered reloading, leaving a script early and continuing to play after the last prompt. See the [breaker lesson](design/lesson.jpg) and [three-remote opening](design/records.jpg).

### Chapter difficulty

Each player policy made one unguided attempt per chapter on all 32 routes, repeated 16 times against the default chapter opponents. The first two deals repeat across routes. Wins by story objective are included in total wins.

| Player policy | Attempts | Total wins | Wins by story objective |
| --- | ---: | ---: | ---: |
| Operator | 5,120 | 3,936 | 3,390 |
| Architect | 5,120 | 4,111 | 3,485 |

Both policies achieved all 12 objective variants. Architect won 101 of 256 Runner finales and 123 of 256 Corp finales. Human playtime, difficulty and learning outcomes remain unmeasured. See the [results by mission and matchup](bench/campaign-missions.csv) and [chapter guide with spoilers](story/RULES.md).

```sh
npm run check
npm test
npm run build
node --experimental-strip-types story/benchmark.ts campaign-missions 16
```

## Previous beta measurements

The remaining sections record release `last-address/1-c189bf4353b3908a`, before the mission and lesson changes. Measurements used Node 22.22.2 on an Apple M3 Max.

## Playable cards by set

These counts compare the executable registry with the bundled card pool. Each card counts once, even when it has several printings. A module can be playable while some interactions still resolve incorrectly.

| Set | Playable | In pool |
| --- | ---: | ---: |
| System Gateway | 77 | 77 |
| Elevation | 82 | 82 |
| Vantage Point | 66 | 66 |
| Rebellion Without Rehearsal | 65 | 65 |
| The Automata Initiative | 65 | 65 |
| Parhelion | 63 | 63 |
| Midnight Sun | 65 | 65 |
| Uprising | 65 | 65 |
| Downfall | 65 | 65 |
| **Total** | **613** | **613** |

Included are 606 NSG designs and seven earlier designs reprinted by NSG. The two teaching identities are restricted to starter play.

## Rulings and timing

The [manifest](public/manifest.json) links **859 of 864** bundled NetrunnerDB records to passing assertions by file, line and behavior. Five records concern art, flavor or etiquette. There are no unclassified records. The inspector also shows the source verification flag, which is independent of our own test results. A fixture label appears on 261 records. Examples include stand-ins for historical cards outside this pool.

A row can contain several questions. The test title identifies the behavior exercised. These counts do not establish complete coverage of all clauses, card pairings or the Comprehensive Rules. See [remaining risks](story/RULES.md). The build runs the tests and fails on missing or invalid references. There are no skipped tests.

Tests cover both seats exchanging priority, the final click, terminal operations, rez and score timing, forced encounters, redirection, simultaneous triggers, prevention, persistent access effects and repeated payments inside a single break. One regression checks that Shackleton Grid can wait until Cleaver's second payment with **If able**. **Smart** asks once and remembers the decline during that break. Another checks that the Runner can request an opportunity to use Self-modifying Code between Corp clicks after passing earlier.

## AI wins by side and difficulty

Each cell gives **Corp wins / Runner wins**. All nine settings used the same 720 opening deals from 90 constructed deck pairs.

| Corp ↓ / Runner → | Apprentice | Operator | Architect |
| --- | ---: | ---: | ---: |
| Apprentice | 391 / 329 | 357 / 363 | 295 / 425 |
| Operator | 426 / 294 | 408 / 312 | 333 / 387 |
| Architect | 441 / 279 | 424 / 296 | 370 / 350 |

Difficulty improved each side's aggregate wins against every fixed opponent setting. The [6,480 games](bench/constructed.txt) included 1,670,742 decisions. Policy selection averaged 0.0196 ms across parallel workers. These timings exclude networking, persistence and rendering.

See [AI experiments](AI.md) for the larger 21,600-game matched comparison, tests on altered decklists, outcomes of deliberately leaving agendas exposed, and the learned Runner model. The two seats stayed close overall in those Architect games, at 1,895 Corp wins and 1,705 Runner wins. Matchup differences were large.

```sh
WIDE=1 node --experimental-strip-types selfplay.ts 8 summit > results.txt
node --experimental-strip-types metrics.ts results.txt
```

### Earlier defense experiment

Before testing the wider deck pool, we compared the [original](bench/previous.ts) and [defensive](bench/guarded.ts) policies across 11 deck pairings. Turns ending with an agenda lacking active or affordable ice or Manegarm fell from 2,745 of 19,402 to 0 of 22,446 against the old Runners. [Results](bench/paired.jsonl) and the [earlier Gateway difficulty matrix](bench/difficulty.txt) are retained. The current policy deliberately relaxes the protection requirement for some asset-heavy decks.

## Engine, recovery and campaign

```sh
npm ci --offline --ignore-scripts --no-audit --no-fund
npm run check
npm test
npm run build
node --experimental-strip-types fuzz.ts 5000 95000
MANUAL=1 WINDOWS=1 node --experimental-strip-types fuzz.ts 800 100000
node --experimental-strip-types story/benchmark.ts
```

An offline reinstall with a fresh npm cache, type checking, **546 tests** and the build passed.

| Randomized matches | Completed | Decisions | Sampled restores | Errors |
| --- | ---: | ---: | ---: | ---: |
| Smart stops and automatic spending | 5,000 | 928,498 | 212 | 0 |
| All stops and manual spending | 800 | 497,290 | 40 | 0 |

The randomized play runs preceded adding deck composition and first-Double information to the AI views. All 611 constructed card IDs appeared as identities, choices or focused cards. Restores reproduced the board at decision 80. The sampler checks hidden hands, exclusive decision authority, counters, attachments and stalls. Seeds 95301 and 97583 revealed a bug in Urban Art Vernissage. Returning Living Mural now correctly trashes GAMEDRAGON Pro still attached to it.

The [multiplayer tests](tests/server/network.test.ts) cover private access on restart, mixed revisions, approvals, cancellation, stale votes, chat limits and replay consent. The server can rewind an unfinished game to a recorded decision, including after hidden information was seen. The active path and bot memory roll back. Human knowledge and chat persist.

The second teaching deal opens with Sure Gamble, Overclock and Carmen. The campaign benchmark covered 640 attempts over 32 routes. Both simulated player levels won the two fixed teaching deals. Median decisions across ten first attempts were 767 for Operator and 925 for Architect. This includes losses and excludes retries and reading. Human playtime remains unmeasured.

## Browser play and animation

The [desktop](design/game1440.jpg) and [phone](design/run390.jpg) checks used headless Chromium, mouse, keyboard and touch emulation. They covered both sides, direct plays, server targets under ice and root cards, linked highlights, install drags, destructive replacement, a one-click break with the wrong breaker hidden, and “Continue past ice.” A nine-card hand and discard selection worked at 1440 × 900, 390 × 844 and 720 × 450 at 2× scale. The last is comparable to the area available at 200% desktop zoom.

Two independent seats used chat during a private R&D access. An incoming message preserved an inspection. The seats reconnected, approved a rewind, accessed the same card, finished, reviewed exports and consent, and completed a rematch. A solo rewind restored money and an earlier rig. A fresh profile completed all ten campaign chapters, reloading at choices and retrying losses on Apprentice. The walkthrough skipped dialogue and used Architect to choose the player's actions.

### Frame delays

Five fresh Chromium launches per condition sampled the first deal, inspecting and playing Sure Gamble, and a run. The probe measures intervals between animation frame callbacks without taking screenshots. The table gives the highest 95th percentile across all stages and trials. [Raw stage results](bench/animation.json) include browser long tasks.

| Condition | Intervals | Highest stage p95 | Slowest | Intervals ≥ 50 ms | Long tasks |
| --- | ---: | ---: | ---: | ---: | ---: |
| Previous fullscreen PixiJS overlay | 1,879 | 58.3 ms | 1,216.7 ms | 23 | 22 |
| Same build, WebGL disabled | 2,718 | 9.3 ms | 33.6 ms | 0 | 0 |
| Current CSS and Web Animations | 2,745 | 10.2 ms | 16.3 ms | 0 | 0 |

Disabling WebGL in the old build removed the large delays in this environment. The new effects animate individual cards, counters and the run path. The client script shrank from 1,752,703 to 814,259 bytes. Real mobile devices, different graphics drivers and longer sessions may behave differently. The measurements do not establish a universal frame rate.

### Historical browser checks

The [Python walkthroughs](https://github.com/PenguinToast/trace-seven/tree/e821058338276c2170e1a53edad16ed23b683015/game/design) used earlier versions of the campaign, table controls and guest multiplayer. For current checks, use the [responsive walkthroughs](#responsive-ui-checks), [card interaction checks](CARD_AUDIT.md#reproduce-the-checks) and [mobile match benchmark](tests/audit/mobileMatch.mjs).
