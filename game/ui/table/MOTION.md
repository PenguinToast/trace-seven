# Animating the game board

The confirmed game state owns the card and its controls. An animation illustrates a change already in that state. Players can act again while it runs. Every effect needs a way to finish, a way to stop, and a decision about what happens if the same card moves again.

Use the decision’s events, receipts and stat changes to choose the effect and its source. Use the two boards for location, visible art and animation endpoints. A spend and refund can have identical starting and ending balances. When a decision is missing or an older recording lacks a field, animate the visible transition without assigning an action or source from the difference.

Resolve causal links with [eventByRef](../../engine/eventWindow.ts) in the same viewer’s window. Event IDs are opaque. Use `eventRef` when keeping a link and `eventPosition` when ordering flights or choosing the latest arrival. If the linked event has left the window, keep the receipt separate. Matching captions, amounts and card titles cannot recover an event’s identity.

## Keep the board responsive

Before adding state or a measurement, identify what changes during **selection**, **pending input** and **server confirmation**. Profile each separately. A new offer can leave the visible cards unchanged. A font load, language change or fold can change the layout without a new decision.

| Work | Reuse | Check |
| --- | --- | --- |
| Change a price, target or warning | [Decision and selection](useTableControls.ts), [card intent](cardIntent.ts), [ability grid](AbilityGrid.tsx) | All ways to play the action show the same price and send the current command. |
| Change a card or log row | [Local updates](#keep-local-updates-local) | Count renders of an unrelated server, card and feed entry. Open a menu while a command is pending and retest after acknowledgement. |
| Move or highlight a card | [Positions](#when-to-read-card-positions), [effect lifetime](#choose-the-lifetime) | Read geometry together. Interrupt during takeoff and landing. Check both seats, replay and reduced motion. |
| Add optional content | [Browser loading](../../COLD_LOAD.md#keep-optional-work-off-the-opening-board) | Check the actual production entry and the first playable control in English and a translation. |

### Keep encounter controls in place

Use [progression](../../decisionLabels.ts) for free passes, inward movement and the Runner's decision to let live subroutines fire. [DecisionPanel](DecisionPanel.tsx) renders the ordinary command once, above the balances and outside the animated, scrolling task. Keep its label, signed key and shortcut together. During the run, [UnavailableProgress](PanelCommand.tsx) holds the same spot and explains why there’s no ordinary command. It accepts no action key. Keep both the target and the balance row stationary. Keep warnings, card answers and shortcuts that also pay or remember a pass outside it.

A second tap there can advance only after another ordinary decision arrives for the same player, turn and server. Never buffer a pass. A press held across a change of decision must release before the player can act again. On [compact access screens](accessCard.css) the access choice can occupy the space of an unavailable Continue. Guard the previous tap location even there. Use the [full-run browser check](../../tests/audit/runProgression.mjs) with the match header and Menu when changing the panel or input handling.

Use [runIce](../../decisionLabels.ts) to find the active face. It can be installed on another server or visible only for a forced encounter during access. Use the public encounter handle for a temporary face. Never expose the hidden card’s identifier.

When stepping through an opponent’s moves, the move receipt and the live decision can show the same subroutine at once. Only the decision registers [sweep targets](Cascade.tsx) for its rows, including nested instructions. Drive the animation from those rows. A transcript copy can share their sequence number and text, so counting rendered elements across the task can double the number of targets.

[Encounter offers](encounterOffers.ts) combine the current commands with disabled explanations supplied by the engine. Preserve the order and keys from `arrangeEncounter` when strength, funds or eligibility change. Reuse [SubroutineRow](SubroutineRow.tsx) with the original subroutine index, including when labels repeat. Keep the physical row mounted where possible and supply the newly signed action on each decision. Disabled rows can explain a restriction but have no command or keyboard shortcut.

[The picker](Subroutines.tsx) keeps the scroll position for the same ice. Use [retainPanelScroll](observeLayout.ts) around temporary changes that can clamp a scrolled task or desk. The [grid](AbilityGrid.tsx) measures offers at a common width and can reserve space for full prices while a user changes the selected count. Only reuse a measurement while its inputs hold, including the font and localized labels. Commit any new tile pairings during the font load event so the [board](serverMotion.ts) records the settled panel edge at `document.fonts.ready`. Otherwise the first payment can move the hit targets even when the panel starts and ends in the same place. Use `observeLayout` for an initial fit before paint and to coalesce resize notifications during rotation.

Keep pointer handling in [useTapGuard](useTapGuard.ts). A press can begin on one offer and end after a receipt enables another under the same finger. [Repeat handling](repeatAction.ts) checks each extra command against the next acknowledged, undoable decision, including the copy, mode and quote. Retain the current data attributes on interactive rows so the guard can identify the target. Preserve keyboard activation, inspection and deliberate taps on distinct choices.

Use `nextInspection` to refresh an open inspector or card menu after an ability. Resolve the same visible copy in the new seat view, even if its last counter is gone. A new prompt, priority change or departing card ends inspection. Only `nextRepeat` can authorize a queued press. Keep its button mounted through the update and replace its action key.

### Keep layout and paint local

[Hosted fan placement](fanPlacement.ts) leaves room for a turn prompt and command row when opening. An advance can add both a scoring reminder and End turn. Keep the cards under the pointer while the decision changes, even if the host moves. Refit if the current bounds no longer clear the controls, or if the player scrolls the host or resizes the board. Use the same decision bounds when placing hover previews.

Keep the desktop grid row explicit. An implicit auto row makes the browser measure the hand to size the table even when only a balance changes. Scope relational CSS selectors to the part that needs to change. A selector that checks the entire table before styling a descendant can make adding or removing a single badge invalidate hundreds of styles. Use the existing board state when it already answers the question.

Resolve a shared card size on the row inside its sizing container. [`--card-height`](board.css) is an inherited CSS length. This lets Chrome resolve container units and clamps there and pass the result to each card, counter and hit area. Keep the inputs on the row or its ancestors. Check both seats after resizing and changing the number of servers, ice or rig cards. Compare the layout and style cost of the same decision when changing these rules.

Avoid wildcard descendants of `:has()`, including nested rules, negative selectors and rules on other screens in the same stylesheet. Chromium can combine their invalidation rules. A change in one card can then force it to recalculate styles across the desk. Prefer a property set on the subject, a named child or an attribute derived from the condition that renders the control.

Scope a changing CSS variable to the smallest subtree that uses it. Only the far row cares how much room the opponent's hand reserves. The fan owns its remaining dimensions. See [what happened when a fan grew by five pixels](../../bench/gachapon.md).

The table owns a permanent `.tableEffects` parent with `display: contents`. Use `appendEffect` for transient, out-of-flow siblings such as held cards and credit trails. The damage readout shares this parent and still uses the arena’s grid cell. Removing one effect keeps the arena and decision panel out of the affected sibling list. Keep temporary colors on their individual cues. The end of the game can tint the result at table level.

Keep hit areas stable. Move a live pointer with a transform relative to its ring and fade transient highlights with opacity. Let the browser release those layers when motion ends. Trace a real sequence of moves and check layout, paint and compositing before adding layer hints.

A pointer can enter a server and commit a run before the hover animation ends. Fade the fixed lights on the frame, current ice and available breaker. Keep the light through the change from aiming to running. Switch the action label, resource colors and legal card outlines with the decision. Interpolating shadows and borders here requires main-thread paint during the change of phase. Mount the breaker tether, break signals and installs inside the shared effects parent.

On ordinary board cards, keep the crisp edge on the rounded button and the soft `--card-shade` on the rectangular `.cardShade` behind the print. Its inset and spread cancel. Chrome can redraw many overlapping shadows with far fewer GPU rendering passes. When a special state replaces the whole shadow, set `--card-shade: none` alongside its light. Keep the print first in the button for flight and flip detection. Stacked copies share paint order and keep their original shadows.

[Run trails](runTrail.ts) share the same cubic control points in SVG and WebGPU. On entering a game with motion enabled, [prepare one pipeline](trailCanvas.ts) asynchronously. Keep it across matches in the same page. Use SVG immediately if it isn't ready or the device was lost. Retry after a device loss on the next match. Only coordinates and time go to the shader. Keep the canvas bounded to the path and its glow, follow the animation clock, and release the buffers and frame callback on completion or interruption. The card art, decisions and progress marker remain independent of the trail.

For the [breaker cue](runTether.ts), wait for the automatic pan, the breaker's arrival and any glides that move either endpoint. Check motion state while waiting. Measure both visible cards once at launch. A new decision cancels an obsolete cue even if it names the same breaker and ice. Further payments with that pair should leave the cue off. Allow input throughout, and test a panning encounter alongside one on a stationary board.

The same pipeline draws the strike, ring and fragments when ice or a card stops the run. Sample the two edges or curved path once. If the source is offscreen, show only the marker breaking. The label and resolution stay in the DOM. Preserve the original SVG fallback and cancel the overlay if the board moves.

Watch paints as well as layouts around a moving subroutine highlight. In Chrome even an empty scroll range on the [resolution panel](Cascade.tsx) can make its ancestors repaint every tick. Enable scrolling by default. Observe the panel and its contents while it is in the decision area. Suppress scrolling only while everything fits. A header or row can grow after the panel hits its height limit.

Use `PERF_WEBGPU=1` and `PERF_WEBGPU=0` with the encounter benchmark to compare both renderers on the same build. Set `PERF_INSTALL_MS=225` to make the first run while the install is settling. Add `PERF_INSTALL_RUN=2` to install just before the second encounter instead. Set `PERF_END_MS=1280` to include the full stop and cleanup at Steady speed. The usual 600 ms interval exercises interruption. Report repeats separately from first use. A ready application pipeline doesn't guarantee Chrome and the driver have already initialized every presentation resource. Only replace an existing effect when the measured benefit justifies a second rendering path.

Read `documentLayouts` alongside `documentLayoutMs` and `mostDirty`. Chrome can start at the document root to lay out a single out-of-flow canvas and its ancestors. Use `PERF_TRACE`, `PERF_STACKS=1` and `PERF_INVALIDATIONS=1` in a separate diagnostic run. Match the invalidated elements to the next layout. A geometry read that triggers a layout can be paying for changes made earlier in the decision. Time the game again with just the frame and timeline events.

Measure a new [run rail](RunTracer.tsx) in the first resize notification, before paint and before the signal takes aim. The absolute rail cannot size the site. An existing rail also follows decision changes within a fixed ice bank. Finish measuring the mat, fan and destinations before mounting decorative pulses or SVGs. Keep the stacking context of fading lights stable at both ends of a fade. Retain tint elements only on the short live feed and preserve the group key as a turn heading scrolls out of that window. These effects need no permanent GPU layer.

For a moving install, keep the artwork and visible tally on their original clocks. Finish the hidden initial counter pulse. Keep the original dash animation from takeoff. Delaying its start until the dash reached the path increased partial frames during an overlapping decision on the compact board. Check interrupted installs as well as complete flights, since the player can start another action before landing.

Use a rectangular clip for the sweep inside each resolving subroutine. In hardware Chrome a rounded clip around this moving layer required additional GPU pipelines the first time the ice fired. Check the first invocation, repeats and a new match in the same browser. Use the [encounter benchmark](../../bench/play.mjs) with `PERF_ACTION=encounter`. Capture `PERF_GPU=1` and `PERF_STACKS=1` separately from timing. A fresh tab or game can still reuse browser and driver caches.

### Keep local updates local

- [Table](Table.tsx) shares one decision and selection across the mat, rail, desk and dialogs. Pass each region just the state it displays. Keep popup contents and hints outside the board props. For example, the Archives tab needs to know when a discard choice is open. It doesn’t need the contents of the hand viewer.
- [Controls](useTableControls.ts) index each copy’s offers once per decision and recompute routes for selection and drag. Keep those offers and faces tied to the current seat’s actual view. A new decision or reconnect may change legality even if the card looks identical.
- [The server row](Arena.tsx) can stay mounted without rendering while a command is pending if its ice and roots have no offers, warnings or unavailable actions. Destination presses still go through the current command guard. If a new server control needs to display or act on pending state, include it in `serverControls`.
- [BoardCard](BoardCard.tsx) resolves the current action. [CardTile](CardTile.tsx) renders its plain display data. Compare only that copy’s display data across snapshots. Language and artwork remain reactive. Keep menus and hosted-card controls bound to the current decision.
- [useTableEvents](useTableEvents.ts) forwards events to the most recently committed handlers. Never use it to derive labels, enabled states or other render inputs. Use explicit dependencies for computations. Use `useShallowStable` only with a fixed set of fields in a fixed order.
- When a decision invalidates transient state such as a keyboard sequence or a log preview, clear it only if it’s active. Dispatching an unchanged value in a layout effect can schedule another render before paint. Check the pending and confirmed updates separately and measure frame delivery with render instrumentation off.
- Keep static marks, sleeves and icons keyed by their visual inputs. Pass pile counts and limits to the seat controls and read the latest cards when the player opens a pile. Visibility can change without a change in count.
- A regrouped log can contain new objects for old rows. [Compare the caption and receipt inputs](matchLog.tsx) per row and retain active links, disclosure state and timestamps. Choose the full log’s default clock from the actual pane width before rendering its history. Keep chat bylines independent of new decisions. Fade the log in only when it was hidden.
- [CardPrint](../cards/CardPrint.tsx) and [hover previews](../cards/cardPreview.tsx) share the [printing lookup](../cards/cardArt.ts). Match the original to its exact thumbnail, including full-size URLs from the log. Paint the thumbnail behind the original while it loads. Keep one image box and reveal the selected print once. Key each image by its resolved URL so a late response can’t replace another face. On portrait holds, size the card from the space left by the controls before the original decodes.
- Take geometry measurements on changes to layout inputs, resize, or scroll that moves the measured items. Collect visibility and slot measurements before adding feedback. Mark out-of-flow lights with `data-motion-layer` so mounting or removing them won’t trigger another measurement of the whole mat. Never apply that marker to an element that takes up space.
- After a hand card finishes tilting, update just its departure slot. Read a preview’s anchor before mounting at its final width. Measure wrapped notes and counters only when present. Translate the preview when the anchor scrolls.

### When to read card positions

[CardRows](cardRows.ts) records installed cards' screen rectangles at each decision. React can remove a card before an effect learns that it departed. Keep its previous origin for the flight. [Server motion](serverMotion.ts) tracks layout offsets for glides independently of hover and rotation. Returning hand cards get their departure poses once the fan has been fitted. Only a new arrival or a card crossing rows needs the earlier destination. Opponent sleeves and hosted tabs have separate visibility rules.

[Hosted arrivals](hostMotion.ts) use the same install receipt and [departure position](installMotion.ts) as other installs. Only the owning seat and an omniscient replay can follow a changed hand handle. Use an anonymous sleeve or the visible pile for a public zone. An unknown origin can appear at the host. Keep a departing tab or hand slot through a choice while the same handle is resolving. Clear it on a change of perspective or timeline. Check the resting destination against the resting bounds of its scrolling row.

An [open hosted fan](hostFanMotion.tsx) can give a departure a more precise origin. When the order or membership changes, snapshot visible copies before React removes them. A hidden fan or a copy scrolled out of view supplies no origin. [Pass the rectangles](fanOrigins.ts) to the board for that decision only. Keep artwork and event visibility in the seat's ordinary trash, install, return and scoring paths. Mount these flights beside the fan so the board's stacking context cannot hide them. Start a single self-trash in the same paint as the reflow. Glide surviving controls from their painted positions and scale only the backdrop. Hold its size during the last fade. Pointer presses pause the glide and reduced motion skips the snapshot.

[Score hosts](hostMotion.ts) use the open drawer's tab, the visible score row or the owning player's point meter, in that order. Capture a departure before the row changes, giving an open fan's visible copy priority. A scored agenda can receive a resolving event directly from its public ribbon portrait. When a hand card gets a new handle, only the seat's move receipt may link its earlier hand or chooser position. Without a visible origin, show the projected face or sleeve arriving at the score area. Point changes light the meter and the agenda's effective value. The tab shows any signed modifier from projected conditions, separately from agenda counters. Keep score drawers current from the next projection and return to the fan when a nested inspection closes.

Batch the reads. Chrome can answer many of them from one layout. Compare the time spent reading an already laid-out board with the cost of any cache lookup, invalidation and animation checks. Benchmark real decisions and frame delivery separately. When checking saved positions, compare individual cards against fresh rectangles during a slide or a pan. Chips, choice badges and stacked copies can change the spacing even when the outer box stays the same.

### Profile changes

With the [responsive browser setup](../../CHECKS.md#responsive-ui-checks), run from `game/` after building.

```sh
node --experimental-strip-types tests/audit/runSequences.mjs
./with-bun ./postgres run node --experimental-strip-types --test bench/table.mjs
./with-bun ./postgres run node --experimental-strip-types --test tests/audit/rapidActions.mjs
```

The [two-seat walkthrough](../../tests/audit/runSequences.mjs) checks which subroutines, ability buttons and inspect controls are reachable at the same screen coordinates before and after a strength or funding change. It runs in Chromium at 390 × 844, 568 × 320 and 1440 × 900. Repeat affected paths across the full responsive matrix, including WebKit, folds and long translations. Run `npm run check` for the [rendered decision audit](../../tests/checkDecisionPanel.ts).

The [benchmark](../../bench/table.mjs) opens and dismisses the menu, inspects one card and takes three payouts on a populated board. Compare several runs on the same machine without other builds or browser tests. It reports Chromium script, style and layout time in milliseconds, layout counts and the 95th and 99th percentiles of animation-frame callback intervals. Callback intervals don’t measure display or GPU frame delivery. The [walkthrough](../../tests/audit/rapidActions.mjs) holds the first request so all the inputs land before the next decision. Each move still needs its own confirmation.

For [isolated table](../../tests/audit/browserTable.mjs) comparisons keep the [opening style](../../openingShell.ts) ahead of the game stylesheet on both versions. It sets the body's font throughout play. Check the computed font and settled decision height against a built match before attributing a first-tap reflow to motion. Capture stacks and compositor diagnostics separately from timing runs. Count overlapping Paint spans once when reporting elapsed paint time.

For a [gameplay trace](../../bench/play.mjs), the default runs full Chrome headless with an isolated profile, a 1482 × 861 viewport and 2× scale. It does not open a desktop window or take focus. Set `PERF_CHROME` to an installed Chrome for Testing executable if the default Chrome cannot run isolated profiles. The benchmark fails if hardware compositing or rasterization is unavailable. It never falls back to a visible window.

Headless frame counts describe the offscreen compositor. To check delivery to a display, explicitly opt in with `PERF_FOREGROUND=1` when taking focus is acceptable. Keep the window fully visible at the same size and display scale across trials. Compare builds in the same mode and report the two modes separately.

```sh
PERF_TRACE=/tmp/play.json ./with-bun ./postgres run node --experimental-strip-types --test bench/play.mjs
PERF_ACTION=payout PERF_TRACE=/tmp/payout.json ./with-bun ./postgres run node --experimental-strip-types --test bench/play.mjs
PERF_ACTION=advance PERF_TRACE=/tmp/advance.json ./with-bun ./postgres run node --experimental-strip-types --test bench/play.mjs
PERF_ACTION=damage PERF_TRACE=/tmp/hit.json ./with-bun ./postgres run node --experimental-strip-types --test bench/play.mjs
PERF_ACTION=recap PERF_TRACE=/tmp/recap.json ./with-bun ./postgres run node --experimental-strip-types --test bench/play.mjs
PERF_ACTION=discard PERF_BUSY=1 PERF_TRACE=/tmp/discard.json ./with-bun ./postgres run node --experimental-strip-types --test bench/play.mjs
PERF_BUSY=1 PERF_ACTION=inspect ./with-bun ./postgres run node --experimental-strip-types --test bench/play.mjs
PERF_BUSY=1 PERF_ACTION=breaker PERF_PHONE=1 ./with-bun ./postgres run node --experimental-strip-types --test bench/play.mjs
PERF_BUSY=1 PERF_WEBGPU=1 PERF_ACTION=encounter PERF_INSTALL_MS=225 PERF_END_MS=1220 ./with-bun ./postgres run node --experimental-strip-types --test bench/play.mjs
```

Use `PERF_BUSY=1` for eight servers with three ice each, five remote roots and eight installed Runner cards. Run both the default interaction sequence and the encounter preset. Add `PERF_PHONE=1` for a 390 × 844 touch viewport at 3× scale on the same computer. Check the first run after installing separately from repeat runs and stops.

The Inspect preset opens and closes the same card eight times without advancing the game. Compare the first pair with the next seven. For runs, check the frame between the click and the server reply as well as the confirmed decision. If Chrome begins draws on time but delivers several together, compare `StartDrawToSwapStart` and `SwapEndToPresentationCompositorFrame`. Use a separate GPU trace to count raster passes and check waits for submission.

For the 60 fps target, divide the sum of `over16_7ms` by the sum of `deliveryIntervals` across the actions of interest. [Compositor reporting](../../bench/compositor.mjs) measures time between deliveries, including partial updates and intervening dropped slots. It excludes gaps spanning idle or missing slots. A partial update can arrive on time. Report partial and dropped slots separately, alongside the worst gap. Compare warmed, alternating trials on the same machine without diagnostic hooks.

The benchmark checks GPU compositing and rasterization, then records idle, five hand hovers, card inspection and return, Gain, Draw, an install and a run into rezzed ice. Compare Chrome’s full, partial and dropped frame reports with layout and style time in each action window. The counts exclude refreshes with no update requested. Import the optional trace into the DevTools Performance panel and look for the `play:` timing marks. Run separately with `PERF_STACKS=1` to identify the code that forced a layout. Collecting stacks changes the timings. A read can flush work caused by an earlier mutation.

The payout and advancement presets press the same card three times and check the result. `partialAffectsSmoothness` counts the subset of partial or late updates Chrome flagged as affecting smoothness. Compare fresh sessions with `PERF_WARM_INPUT=1`, which moves the pointer once before tracing. On macOS the first synthesized mouse move in a new renderer can wait for the system modifier-key lookup. Keep that first-use cost separate from the work of opening a preview.

The damage presets follow the Corp through three single losses or two pairs in the same game. Each sample includes the return of the printed names. A separate timing mark records the removal of the damage readout so the next few presentations can be inspected independently. Use a real local copy of the printed card library. The benchmark rejects failed image responses. Report first use separately from repeat hits. To investigate stalls, collect a separate trace with `PERF_GPU=1` and inspect GPU raster flushes, pipeline creation and waits during overlay scheduling. A shader compiled for one match can remain available in the next. Check a different match in the same browser session before attributing a recurring hitch to compilation.

## Choose the lifetime

Use [motionLifecycle.ts](motionLifecycle.ts) for Web Animations on the board. Return the cleanup function to the effect or group that started the animation. Calling it always clears the effect. A normal advance on the same timeline can instead call `advanceFlight`. A seek, seat change, unmount or switch to reduced motion must clear it.

| What moves | Helper | On the next press |
| --- | --- | --- |
| A beam, caption or transient highlight | `clearFlight` | Clears immediately |
| A card already on its way to a pile or score area | `finishDeparture` | Speeds up from its current frame |
| A public reveal or a facedown discard spread | `trackReceipt` | Speeds up on input. Keeps its reading time through automatic moves while the same space is available. A new receipt or prompt takes priority. |
| A card landing in a hand | `trackArrivals` in [handOrigins.ts](handOrigins.ts) | Speeds up while preserving a possible departure |
| A card waiting for a decision | `trackFlight` with `input: 'keep'` | Keeps moving until confirmation or natural completion |
| Two surfaces turning inside the same fan | `trackLocalMotion` | Continues through input and scrolling |

For viewport effects, pass the elements whose scrolling would invalidate the coordinates. Use `afterBoardScroll` to wait for a pan and `prepareFlight` when the destination must stay hidden until takeoff. A pending flight can be canceled before it has painted. A local effect must move with its container.

For a batch of zone transfers, mark the table as preparing only if at least one card enters a hand. The fan might mount mid-flight and needs to hide the incoming sleeve. Transfers between piles can wait for the same pan without marking anything.

Keep a settled hand slot's top and bottom crop as distances. [A carried play](handPickup.ts) slides the clipping edges apart using transforms, keeping the card's coordinates unchanged. If the source is caught mid-flight with a painted clip path, preserve that exact crop instead. A lifted hand card is already opaque. Let the lift animate transform and the queued exit animate translate, scale and opacity. Competing keyframes on the same property can prevent Chrome from compositing the lift. Other flights can request the CSS inset with `handClip`.

[Retarget an automatic pan](focus.ts) when the mat’s measured layout height shrinks. A moving hand can briefly inflate the scroll range. Aiming past its resting position lets the browser clamp the scroll on every frame of the glide, which interrupts flights starting during that glide. Use the bottom measured for the board update, without reading geometry during the pan.

When a flight uses the mat itself as an anchor, the browser can adjust the scroll position as a hand closes a gap. Allow a queued event at the original position or a shift up by at most one pixel if the vertical scroll range shrank. Measure from takeoff so several small scrolls can’t accumulate. Horizontal scrolling still clears the flight. Check this by confirming sabotage with the Corp hand scrolled fully into view on a short phone.

When keeping the bottom of the hand in view, skip scroll writes of one pixel or less. Otherwise, rounding a hand offset can dispatch a scroll on a stationary board and dismiss a receipt. Keep this tolerance at the source of the write so deliberate scrolling still interrupts the flight.

Call `measureFlightMat` with the other takeoff measurements. Pass the result to `trackReceipt` or as an anchor to `finishDeparture`. This avoids reading layout just after overlay insertion on a board at its scroll origin. If the board is already scrolled, the tracker needs the range after the hand starts moving so it can distinguish a clamp from player input.

`trackFlight` owns all animations in the batch. It cleans up on completion or cancellation of the longest animation, or an explicit `end`. Use `startTogether` when two surfaces have to match frame for frame. `input: 'finish'` accelerates a running batch without seeking it. Supply `advance` only if you can check that the destination remains valid. Use `groupFlights` to keep ownership of effects still finishing across revisions.

### Give a played card a distinctive reveal

List the choices for a canonical card ID in [cardAnimations.ts](../../cardAnimations.ts). Each name is a stable cosmetic key with a matching [design](playDesigns.ts) and a translated display label. The standard reveal needs no key. Missing choices, unknown names and designs for a different card all keep the standard reveal.

Use the side and ID from the viewer's public `play` event to select the playing seat's design. Both seats see the same choice across printings and languages. No hand inspection, render subscription or preload is needed. A compact caption, public group or lockdown dock keeps its own presentation. Some actions can paint a separate effect on the mat behind the receipt.

Build a [PlayAccent](playAccent.ts) with [`design(width, draw)`](accentPaths.ts). It keeps only static paths and keyframes after first use, shared by previews and matches in the same tab. Create new DOM nodes for each reveal. Never keep a reference to a seat, match or running animation in a design.

Choose a gesture and palette from the card's illustration and its effect in the game. Check it against the print at table size as well as in the enlarged preview.

Use up to four layers of static SVG paths for a play. A fifth can carry the final impact in a victory scene. For gradients and groups, use a layer’s `svg` field with bundled illustration code only. Never insert text or values from a match into SVG markup. The renderer gives each flight its own gradient IDs. By default they sit behind the print. An inset effect starts on the illustration and can extend past the sides, leaving the title, cost and rules clear. The print spans x = −50 to 50 and y = −70 to 70. A percentage translation uses the print as its reference box. Keep the painted paths within the height of the print and declare the total horizontal span (including travel) in card widths. The reveal skips an effect that would exceed the measured mat width. Keep paths simple. A layer can include a static gradient for reflected light. Avoid filters, font glyphs and external resources.

Use only transform and opacity keyframes, with transparent endpoints. Offsets 0 and 1 correspond to `cardReveal.face` and `cardReveal.release`. The flight applies speed and owns interruption and cleanup. Leave card movement, captions, counters, decisions and the destination to their existing owners. To animate a different kind of event, first identify its public source and the flight that already owns that moment.

For an installed asset, require a fresh rez receipt and a public, rezzed face on the same copy. Never select a design from the Corp's private pre-rez face. [Root power](rootPower.ts) uses the Corp's choice in both views and keeps the effect on the installed card after the usual turn or unlock. It accepts only inset designs like [Molten core](moltenCore.ts). Anchor the effect to the illustration. Let it reach past the sides of the print, keeping the cost, title, tokens and rules clear. Layout containment on the overlay keeps distant fragments from lengthening the scroll area. This uses the same paths and timing as the personalization preview. The last layer shares the existing pulse's cancellation path. No extra geometry reads or enlarged card are needed.

For example, two ticks can share one layer if they move together.

```ts
const marks = design(1.4, () => [{
  art: [line('M-68 0h14M54 0h14', '#73f5d7', 2)],
  frames: [frame(0, 0, 'scaleX(.7)', 'ease-out'), frame(.5, 1, 'scaleX(1)'), frame(1, 0, 'scaleX(1)')],
}])
```

### Other public actions

For a Runner install, match the receipt to a faceup copy on the rig. [Switchblade](switchblade.ts) swings out past Jeitinho’s edges when the card lands, even from the heap. [Install motion](installMotion.ts) keeps the same input, cancellation and offscreen behavior as a standard install. Knowing a private ID never suffices.

Chastushka's [Shattered glass](shatteredGlass.ts) lights the leading fist and sends two groups of shards spinning apart. The run relay holds the public face for another 420 ms at Quick speed after the opponent's sleeve turns over. [Run uplink](runUplink.ts) adds the same interval to the signal from the ribbon. If following HQ scrolls the ribbon away, the card and signal start at the opposite edge of the mat. Input still interrupts the flight.

End of the Line's [Polar night](polarNight.ts) keeps the figure visible between two curtains of violet and green light. If the public play and a matching nonlethal hit arrive together, the aurora crosses the mat behind the damage receipt. With a prevention window the effect decorates the print. A fatal hit can carry the light onto the source card in the finale. None of these effects adds a delay to a player's decision.

[Blast radius](blastRadius.ts) follows the outcome. The reveal for Measured Response shows the skimmer flying past. Use the mat behind the receipt if the card has no room. Mount damage backdrops after reading landing geometry, in the same frame. Reserve the debris and impact for a positive, attributed damage event. Payment, refusal and prevention can resolve in later snapshots. An option to take damage is not evidence of a hit. The Corp’s choice and the fresh public damage receipt suffice without consulting either hand or carrying over a pending effect.

Deep Dive’s [Undertow](undertow.ts) runs on the public play. The [spotlight](receiptAccent.ts) follows the chooser summary on the deciding seat, clear of the access buttons, or the public group on the other seat. When the Runner wins on points with Undertow equipped, look up `agendaWin.at` in the viewer’s log. Show the [winning dive](FinalePrint.tsx) if the winning steal’s cause names Deep Dive and identifies its play with `playAt`. Older replays without `at` can use `agendaWin.deepDive`. Either access can win. Double dip requires two steals from the same play. `agendaWin.source` identifies the stolen agenda.

Use the Corp’s [Kinetic strike](kineticStrike.ts) on a tag or a positive damage receipt that names Orbital Superiority. A tag extends the hold of the [score arc](agendaArc.ts). A later tag uses the spotlight. On a nonlethal hit the [damage flight](damageMotion.ts) shows the strike first, then the losses. In the flatline scene the pulse collapses on the fourth impact. A score with no such effect retains the standard presentation. Both rewards offer all their outcomes in the same preview and never publish an outcome selection.

### Animate a win condition

Add the explicit condition and its winning side to [boundaryPolicy.ts](boundaryPolicy.ts) and its scene to [VictoryStage](VictoryStage.tsx). The four built-in scenes play independently of equipment and awards. For a card-specific points finish, check the winning seat’s equipped design and decisive receipt. During a live finale, keep the log and the announcement while skipping board pulses beneath the scene. A title in the log or a card on the board is insufficient. [Match boundaries](matchBoundary.ts) own the result clock and Skip. [VictoryPulse](effects.tsx) uses the same scene for forward playback and spectators, dismisses on input and stays quiet when seeking or opening a finished match.

The condition identifies [Superdeep Borehole](BoreholeWin.tsx) and [Jeitinho](JeitinhoWin.tsx). Jeitinho allows extra time for the three strokes. The last one splits two identical static, diagonally clipped views of the city. Keep the foreground prints separate from the scenery.

For a [flatline](FlatlineWin.tsx), only use the fatal damage source in this viewer's transcript. A missing source or a hand-size flatline gets the monitor alone. When the source is End of the Line, the Corp's equipped Polar night spreads from the illustration during the pulse. For Measured Response with Blast radius equipped, the skimmer breaks apart as the pulse collapses. Center the flash and the pressure front on the hull. Keep the printed vehicle veiled through the fade so it does not reappear intact. The two burning sections rotate and fall beyond the card edges. Reserve room on both sides. Neither design adds time to the finish. [R&D exhaustion](ExhaustionWin.tsx) shows the failed read. A draw can fail with cards still in R&D. Use the public remaining and required counts if available, never card faces.

[Table motion](motion.tsx) retires earlier flights and skips new board animations and card measurements for a dedicated ending. An ordinary score or damage animation could otherwise cover the scene. Size it within the active viewport segment. Use the stage's `--end-time` for opacity and transform keyframes. The scene fades from 72% to 88% as the receipt appears at its final position. Keep the discrete pointer handoff separate from the fade so the latter can run on the compositor. Scenes need no timer, geometry reads, frame callbacks or state of their own.

### Show a public group

Read a faceup set-aside, Stack trash, removal from a deck or set-aside pile, or multi-card reveal from the [new events for this viewer](publicPileBatches.ts). For a set-aside, use the typed card list in that event's own caption. Keep order and duplicates. Never fill gaps from the other hand, a private search, the final pile or an unconfirmed selection. Keep the old flight for a recording without the necessary public references. Single reveals, damage, R&D trashes and end-of-turn discards have separate presentations.

Share the group between the [chooser](../cards/CardChooser.tsx) and the [mat](PublicPool.tsx). If the actions cover the whole group in order, the action cards also serve as the reveal. Otherwise, offer an inspect-only list alongside the actions. The other seat gets the same printings without action buttons or pending selections. Suppress the individual flights for the exact events shown. Preserve adjacent transfers, other trashes and the full log.

The mat grid fits the space between the player counters and the action panel. A CSS animation gives each page of up to six cards a reading interval. For Stack trashes, [the exit](poolTrash.ts) measures that page and the Heap once at the end of the interval. It copies the displayed faces and captions into the normal [trash cut](trashCut.ts). Advance after one shared impact, without announcing another change to the count. Keep the short red mark on choices so players can still inspect or install them. For removals, violet shutters meet at the end of the reading interval. With reduced motion the stationary page clock handles both outcomes.

Keep the mat through a quick install or resolution while the space is free. Append confirmed removals from the set-aside pile so a fast shuffle doesn't cut off the offer. Input, a competing receipt, a change of perspective or a rewind can interrupt it. Cancel the outgoing flight with its page. A new chooser only describes its own step.

Replay autoplay waits for the visible pages through the last confirmed trash or removal. Allow time for the reading clock and the following flight, with a deadline even if an animation stalls. Dismissal and manual navigation can end the wait.

Use the source projected with each event or its own caption. Split groups when the source changes. A hidden or shared cause gets no thumbnail or name. A matching play flies into the group header, which keeps the source visible through the last page. Leave room on a short mat for a separate play caption only when it identifies a different card. Keep both pile names and the arrow together. Let the header take its natural height and divide the remaining space between card rows. A [breach replacement](runBridge.ts) can draw a trail in the same step. Mount it inside the table's effect layer so it passes behind the card names.

If an install also resolves the source into the discard pile named on a visible grid, [pulse the pile](playLanding.ts). Keep the full landing when the grid is gone, when more than one play lands there or when the copy, side or destination differs. Otherwise a second flight can trigger layout and repaint throughout the install.

### Successful run

[Run arrival](runOutcome.ts) bounds the light to the rail and the server. The moving tip follows the same curve as the SVG dashes. Transform the four edges of the expanding diamond along their length to keep a thin stroke. Moving these HTML elements avoids repeated SVG layout, without a JavaScript frame loop.

### Breach Archives and look at a deck

[Archives flips](zoneMoves.ts) use the public discard slots named by the breach's faceup receipts. Revealing a card leaves it in the same pile and doesn't choose its place in the access order. Without a picker, [spread](opponentDiscard.ts) up to five newly faceup cards together and return them to Archives. If the group exceeds the space available, show distinct printings with copy counts. **View all** opens the same [read-only review](ArchivesReview.tsx) as the eye beside Archives and the count in either picker. Capture all the new public printings before reactions move them. Keep the receipt through this turn or until another Archives breach. Leave each title in the log. Let an immediate steal take over.

When [Quick picks](../cards/QuickArchives.tsx) opens, use its existing portraits. Keep the titles, tools and action buttons still and usable. **Faceup +N** counts all the newly revealed copies. A collapsed row counts its newly revealed copies even if the one pictured was already faceup. Only turn a portrait whose own copy was revealed. If more than five portraits would turn, measure the list once and skip those outside its scroll area. Keep all the badges and review entries. Expanding a group shows the individual counts. Neither expansion nor switching to **One at a time** replays the reveal. The count and badges remain available with reduced motion.

Keep [access order](../cards/useArchivesOrder.ts) by visible card slot through the breach. Rebuild each action from the current offer. [Numbered handles](../cards/useArchivesDrag.ts) use the shared order gesture. A canceled drag cannot submit a choice. A row action submits just that copy immediately. The footer uses a prefix of the displayed order, stopping at a card that needs its own decision. The server checks the signed plan again at each step.

Keep the picker and its backdrop open across successive offers. [Row motion](../cards/archivesMotion.ts) captures visible card positions just before a new offer or a change in group size. Fade out only the public portrait and title of a removed row. Glide the remaining rows and footer into place, or pulse the range when a group loses one copy. Resize the background separately so the controls keep their shape. Hold a moving target steady on press, cancel obsolete motion on scroll or resize, and skip the transition with reduced motion. Show a confirmed steal and its points beside the remaining card count. Suppress the duplicate agenda flight behind the dialog only when the footer identifies the same award. Keep the same dialog for the last legal choice. On confirmation, [release the modal](../cards/ArchivesExit.ts) and briefly fade its inert surface with the backdrop. New input or a new decision clears it immediately.

Use the [private look receipt](deckPeek.ts) in the looking seat's view for the [ordered list](peekMotion.ts). The first card is the top of the pile. Keep a picker that is already showing the cards. Suppress a stale list after a draw, shuffle or reorder, and retire it on the next decision. Show the list at rest with reduced motion. When both the look and count are public, the other seat gets a separate count-only event. Fan up to five identical sleeves with that count. Never animate an optional private answer for the other seat, even with open hands.

### Show a change in what a card can do

[Score readiness](agendaFeedback.ts) follows the Corp's first legal Score offer for a copy. Sweep the gold outline once, even after the last click or a change to the requirement. A temporary prompt doesn't rearm the cue. The Runner sees only the public change.

For a [forced encounter](runBranch.ts) away from the run position, keep the marker on the attacked server and trace the branch to the visible ice. Retrace it on resumption. A stop or redirect owns its own motion. For [Charge and virus counters](counterCircuit.ts), follow a recorded source to the named copy. If either card is obscured, retain the counter tally.

[Prevention](preventionMotion.ts) uses the amount blocked and remaining on a public prevention event. Shield the Grip if nothing remains. Otherwise turn the blocked pips into shields and leave the pending ones marked. Only a confirmed hit can cut cards. Older recordings without these amounts keep their ordinary text and loss feedback.

### Show end-of-turn discards

The discard benchmark watches three consecutive Runner turns as Corp. Compare the first discard with the next two. Each “Public discard” sample includes a 200 ms wait after the spread layer disappears. To compare launch CPU in DevTools, count the same number of board layer updates on both builds. Stopping when the cards appear can charge one build for an extra update.

As Corp, you see an anonymous sleeve leave the Grip before the discarded card turns faceup in the [spread](opponentDiscard.ts). As Runner, you see a fan of Corp sleeves and the number going to Archives. Gather cards intact and pulse the destination. Reserve the cut and sparks for trashing. The discarding player keeps the [flight from their picker](discardMotion.ts).

Use each confirmed hand-to-pile transfer once, in selection order. It carries the public Runner printing. Its original Grip slot stays private. A discard trigger can install that card before the count reaches the log, so reading the top of the Heap could reveal a different card. Older tapes without those public printings keep their existing count-only flight.

For HQ trashes, `launchHandFlight` replaces the departing sleeve immediately on a settled grid and holds it through any pan. End-of-turn discards already update most of the board, so even on desktop give the turn update a chance to paint first. Damage waits for its readout to mount.

On narrow mats, split public discards into pages so names stay legible. On shallow mats, give the caption one line inside the mat and let the cards return behind the player panels. Keep the discard verb, total and destination visible. For a hidden batch, show the exact count with at most five sleeves. Reduced motion shows stationary pages.

Keep the public artwork paintable under the opaque sleeve and hide the sleeve when it turns edge-on. Check both sides of a flip in Chromium and WebKit. An animation that relies on backface culling can look correct at rest while showing a mirrored surface in flight. A hidden HQ discard should never have a face under its sleeve.

Use [turnFace](faceTurn.ts) for in-place changes of printing or public face. Animate the old and new surfaces in two halves, leaving the button and counters in place. Only the temporary back gets a layer hint. Keep the previous seat-visible artwork or sleeve, and reveal strength with the incoming print. For an identity, reuse the outgoing portrait and fitted reminder within the same seat and timeline. Repeated turns retire the previous pair. Seeking and reduced motion show the settled face. Keep spent clicks by the clocks and leave the identity clear of the compact opponent recap.

[Active plays](activePlayMotion.ts) share the bracketed reveal, flight into the thumbnail, banner wipe and discard origin. The Current and Lockdown have separate public handles and can coexist. [Current reminders](currentRules.ts) share short translated trigger and effect messages across printings when the rule is the same. Use a public choice link for a named card or copied agenda. Keep the reminder inside the Current banner and reserve server pins for Lockdowns. Use the thumbnail's crop for the landing. An interrupted flight uncovers the real control. On a crowded board the compact reveal can flash the Current in place.

[Encounter effects](iceSignal.ts) land on the installed copy, its hosted strip or the temporary encounter portrait. The portrait is the only public target for ice accessed from a hidden pile.

A break can resolve before a grant moves or disappears in the same update. Keep the identities of all rows when grouping consecutive breaks. [Match the hits](breakFeedback.ts) against the rows in the displayed encounter and light only surviving matches. The event’s original positions still describe what happened at resolution.

During the reading pause, use a flat copy at the final size so enlarging a small moving texture doesn’t soften the print. Start its clock with the flight so the two surfaces meet at the same pose.

See the [discard checks and frame measurements](../../bench/discard-results.md) for how the spread fits on short boards and what to compare when changing its timing or rendering.

## Move the same card twice

1. Identify the departure from a confirmed event and the previous viewer's board. A press can be canceled. Two consecutive copies can have the same title or reuse a temporary handle.
2. Sample the current carrier **before** clearing its animation. [cardPose.ts](cardPose.ts) reads the viewport center, printed size and tilt outside any 3D flip. [handOrigins.ts](handOrigins.ts) keeps those values with the old slot, surface and clip. For the destination, use the settled center from [glide.ts](glide.ts).
3. Keep paint onscreen while measuring. [handPickup.ts](handPickup.ts) can hold a card across a layout frame. [cardFlight.ts](cardFlight.ts) builds an inert overlay and applies the player's animation speed and replay rate once. Give the overlay `pointer-events: none`.
4. For a hand arrival, register the rendered slot and its carrier with `trackArrivals`. [motion.tsx](motion.tsx) captures moving origins before advancing the old group. Anonymous sleeves stay anonymous. When there is no visible slot, use [pileAnchor.ts](pileAnchor.ts).

### Pull and return accesses

[Access history](accessHistory.ts) matches the Runner’s focused copy to a confirmed receipt. Native updates can contain a single decision. Keep only a contiguous, seat-visible suffix for this breach or set-aside effect. Drop it on gaps, seek or seat change. Never infer a private deck or hand order.

[AccessPull](accessPull.ts) borrows a printing and leaves a numbered slot in HQ or the installed root. Preserve the slot’s counters and inspect target. Keep the [HQ lift and scan](hqPulse.ts) when the hand is visible. Use the central if it’s tucked away. Scale the lift, turn and reveal together to 70% of the first pull’s duration on consecutive accesses.

[Fit the fan](accessFan.ts) beside the rig or above the Grip when a full print fits. Otherwise measure the edge the decision shares with the mat. Stack the cards in the free corner or, on short landscape and crowded boards, pause on the artwork and leave only a narrow strip. Follow the action hand. Clip the prints at the decision edge, keeping the clip on the mat side of a hinge. Keep the receipt image available when the prints are partly hidden. Use the brief turn and receipt alone when there is no usable edge.

All layouts share the same source, turn, reveal guard and departure. Measure once per fit. A second fit of the opponent’s hand should let the current flight finish. A resize, explicit skip or reduced motion change should settle it immediately. When a decision closes, keep the old crop until each print lifts away. Slide the crop and its contents in opposite directions for a stationary image reveal or a returning card. Avoid animating layout or promoting idle prints.

After a steal from R&D the score tray can take space from the mat. If the mat scrolls and the opponent’s hand is still visible, Auto can remove that hand on the next fit. Use [afterBoardScroll](motionLifecycle.ts) to hold only the unclaimed prints at the old edge until the hand disappears or the usual scoring lead expires. Measure the return destination after this hold. Keep cancellation on real input, navigation and resize.

Keep the card frame and access number visible. Start the wrist turn during the HQ lift. Expose the choices at the same edge as R&D, 108 ms after takeoff at Quick speed. Let the HQ scan and the rest of the flight finish while the choices are live. An early activation finishes the reveal without submitting. A known card never waits. Reduced motion keeps the settled fan or receipt and the source markers, with no travel, scan or choice delay. Sample an interrupted pull for the confirmed steal or trash. Fan up to three remaining cards and show the overflow count on the full fan. Return them last out first back and only while their source is still identifiable. Mix anonymous HQ slots after the return. Retain [in-place HQ turns](hqTurn.ts) and [HQ returns](hqReturn.ts) for views without a pull.

[Set-aside effects](asideAccess.ts) use the disclosed pool, grouped picks and the originating play. [Deal into the picker](asideMotion.ts) once and capture the chosen tile before the dialog closes. Further picks use the remaining pool. Gather only confirmed leftovers on the matching shuffle. Keep the opponent’s public summary and the Archives chooser separate.

## Replace feedback in place

The shared [card reveal and recap](lossMotion.ts) gets its names and visibility from the [viewer’s receipts](cardLoss.ts). R&D losses carry their original Archives orientation. Damage losses are public and ordered. Keep duplicate titles even if a reaction moves a card again. Only the Runner can anchor a cut to a specific grip slot. In the Corp view, start at the anonymous fan or grip counter and reserve room for the damage breakdown. Count new arrivals separately from the names in a recap spanning several hits.

Choose the [cut](cutDesigns.ts) from the confirmed loss. Net damage shears along a stepped seam, meat damage fractures outward and sabotage ignites charges on the opposite diagonal. Keep the straight slash for ordinary trash, core damage and unclassified losses. Use a specific Grip slot’s own hit for a visible loss. Only style a shared damage cut when all the new losses agree. An earlier hit still on the receipt cannot change it.

[Sever](trashCut.ts) clips each half once, then animates transforms and opacity on the flight clock. Draw one strike across anonymous backs. Map its contour into each sleeve’s coordinates at full spread so the edges still line up when tilted. Bring a fan from a Grip counter inside the mat before the cut. Keep HQ and R&D separate. Never use private IDs to match public damage losses to individual sleeves.

Reuse the [card carry](handPickup.ts) with the same delay and duration for a rectangular hand crop. Moving the clip boundaries avoids repainting the masks as neighboring cards lift. Preserve an existing nonrectangular crop when taking over a card already in flight. At a 55 ms stagger the meat shockwave fades exactly when the next trail begins. Keep its last, invisible pose for 33 ms on the flight clock so the two animations change state separately.

Single losses and ordinary plays share the [lift, turn, settle and release times](cardFlight.ts) from takeoff. A damage strike comes first. A private card turns back over after release. Scale the cues together with animation speed and replay rate. Keep the reading time for a group independent. Use solid fills for the labels and eye to avoid compiling gradient shaders when the first card appears. Keep the printed list on its own opacity layer while the damage readout is mounted so it can return without repainting the header. The transient flash above the seat or result has a resting opacity of zero. Let it release its animation layer when it ends. An invisible, forward-filled animation can keep unrelated content on a large composited surface until a later unmount. Preserve the stationary outline in reduced motion.

Build the recap once. Ease the whole page into place with opacity and a small translation. Leave the layout and reading position stationary throughout the hold. Skip the movement entirely in reduced motion. Group by visibility and paginate within the available space. The damage recap draws at most the 12 newest losses. The live region retains every name. Hide the printed list only after mounting the artwork, and restore it on interruption. If both piles need the same space, keep the R&D animation and the damage text.

For a [counter](counterCircuit.ts), keep the permanent number and the running tally in place. Sample opacity, scale and translation before restarting the tally. Match cleanup to its animation so a canceled rise cannot remove a later value. Pulse the opacity of one fixed outline per counter type. An animated dash keeps the main thread painting during any simultaneous card flip. Reuse the pulse on rapid repeats and let each incoming trail finish. The card fixes the tally layer’s dimensions, so it can contain layout without clipping the glow. Remove the last tally with its outline in one step. Store row-wide ice, root and spacing flags on the server row. Use inherited settings for feed visibility. Adding or retiring a local flash should leave other cards and messages alone.

Keep a hosted copy’s projected handle and its outer host together until [the animation chooses a surface](motionTargets.ts). Check the fan’s scrollport before mounting layers. A visible copy gets its own tally, turn and advancement trail. On a shared tab, sum changes of the same kind and sign. Use a plain pulse for mixed changes and leave the individual receipts intact. Mount advancement and purge effects for the fan inside its portal so they disappear when it closes.

Use the [projected counter kind](../cards/cardStats.ts) for recurring credits on permanent badges and signed changes. Keep the badge at zero. A refill adds one fading ring to the badge. Time its finish with the card outline to batch their removal. Read visibility for all affected banks before adding any layers. In reduced motion update balances without the transient effects.

Use the public source’s Stealth marker on its badge, signed change and settled payment share. Keep the credit symbol and any recurring arrow. The corner cuts and strokes are static and travel with the existing layer. Never mark an aggregate pool or combine a Stealth debit with an ordinary debit on a closed tab.

Show settled split payments on the [turn ribbon](paymentTally.ts). If the fan overlaps, use the free space beside it or a clear edge of the arena. On a short board with neither available, temporarily cover the fan title, leaving Close and the cards in place. Measure once per split payment. Keep the overlay out of the layout and let pointer events pass through.

Use the [shared beam](beam.ts) for straight or bent paths between distant anchors. Measure the endpoints once. Scale and translate short strips along the path and scale the fixed-size access ring. Animating the radius or dashes of a viewport-sized SVG can cause layout or paint on every frame.

Lay out the [decision panel](panelMotion.ts) and its neighbors at their final sizes. In the bottom-anchored sidebar and on a stacked player's turn, translate the live panel from its previous top edge. Its stationary slot clips the bottom at the controls and passes pointer input through empty space. Keep the shorter entrance for prompts and pinned run totals. Never keep a copy of a replaced decision alive.

On Inspect and Back, fit the [opposing hand](OpponentHand.tsx) before measuring the rows. Use the same 205 ms glide for the panel and the mat. A press holds both together and an early Back starts from the displayed position. When the scrollable mat shrinks, extend its crop under the moving edge once, excluding that temporary space from hand fitting. Clear it on arrival, cancellation or resize. Read the row bounds before starting any glides or adding departing server frames.

Use the [shared modal](../shared.tsx) for full cards and the match menu. Animate the sheet with transform and opacity and fade its backdrop. Keep focus inside through manual dismissal, let a new game state remove the sheet immediately and skip transitions in reduced motion. On touch screens switch the opener's colors immediately. A lingering hover transition there can repaint the board throughout the fade.

Size the stacked [opponent bar](decisions.css) to its contents. Keep the opponent's name at the leading edge. Respond replaces the waiting light beside the log and fades in with the updated activity. The button works immediately and disappears when the window closes. When the text wraps, glide the bar from the previous edge with the tools fixed below it. This slot shares space with the board, so it still needs the compact layout's scroll and hand adjustments.

On a compact portrait phone, size the [turn preview](LogRecap.tsx) from the existing status. Keep the server and next window in their own grid row under Prepare. Animate only the newest entry and translate the trail inside its clip during a horizontal swipe. Vertical gestures belong to the panel. A new move cancels the old gesture, including its exit animation. A timeout keeps the history for the next update. Dismissing starts a new history without clearing the unread indicator.

If a public group stays on screen through the next decision, either the counters or the bar can change the mat's bounds. Recenter the page with the same glide. Keep its size if there's more room so the crop and captions stay put. Respect the CSS height limit if space gets tighter. Fit each new page and each new viewport independently.

Start the panel and adjacent feeds together. Keep the log header still, the divider with the top of chat and the composer with the bottom. Anchor older entries to the top and the latest entries to the bottom. Preserve the reader’s saved position if the resized scrollport temporarily clamps it. On a press, hold the moving surfaces together. Keep an ongoing slide when a sidebar update leaves its destination unchanged. Refit on resize or fold even if the menu is unchanged. Discard obsolete coordinates for the mat independently.

When a sidebar change reverses, retarget the feeds even if the task hasn't visibly moved yet. Its slide may already have given the composer and divider an offset. Include Back in the very first frame of Inspect when checking this case.

## Check interruptions

For every noticeable change, show the old and new motion side by side. Use interactive playback or high-frame-rate clips, with the same action, size and speed on each side. Include the compact layout when it changes the effect. Sampled animation frames illustrate the design. Measure real-time delivery separately in background Chrome with hardware acceleration.

Follow the [responsive checks](../../CHECKS.md#responsive-ui-checks). Interrupt during takeoff, at the peak and during landing. Compare the final visible pose with the first frame of the next animation. Check successive identical cards, the last card, both seats, manual replay steps, canceled presses, scrolling, reduced motion and rewinds. Hidden hands must leave no card identifiers or preview controls in an overlay.
