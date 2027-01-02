# Trace Seven checks

[Choose checks](#choose-checks) · [Native board check](#native-board-check) · [Responsive UI checks](#responsive-ui-checks) · [Results since build 268](#results-since-build-268) · [Build 268 and earlier](CHECKS-268.md) · [Older reports](CHECKS-archive.md)

## Choose checks

Start with the behavior changed by this task. A shared file may contain card rules, AI hints and UI text. Select the rows for the parts you changed. Other edits in the checkout do not expand your test scope.

Run the smallest set of tests that exercises the change and its failure cases. If a shared contract could break in another component, name that risk and add a focused test there. Reserve full suites for releases, explicit requests or changes whose impact cannot be isolated. Keep the production build and CI checks intact. For documentation alone, verify the changed commands and links.

From the repository root, run `python3 -B game/deploy/check_release_notes.py` to validate the append-only catalog. Run the remaining commands from `game/` after [setup](README.md#start). Read the [shared implementation paths](README.md#shared-implementation-paths) before extending a rule, control or message.

| Change | What to run and check |
| --- | --- |
| Rust backend or engine | Follow the [native checks](rust/README.md#development-and-parity). For rule changes, use the [decision probes](rust/MANUAL.md) to compare both seat views. Use the Rust socket checks for signed moves. Use matched first-watch and board-update timings for performance work. |
| Game code or translation | `npm run check` covers packaging, types, saved decisions, campaign audio, messages, card names and decision controls. Run the affected tests. |
| Tooltip actions | Run `node --experimental-strip-types tests/audit/formatHelp.mjs`. Check tap, hold, hover, keyboard selection and Escape. Losing the tooltip before or during dismissal must leave the selected action usable. |
| Solo opponent pace | Run the [Rust pace tests](rust/server/src/native/matches/transcript/tests/transactions/history/recording/shortcuts/solo/pace.rs) against the checkout’s private PostgreSQL socket. Run `node --experimental-strip-types tests/audit/opponentTip.mjs` and `node --experimental-strip-types tests/audit/opponentSteps.mjs`. Check the opening tip and untouched hand, the shared preference across AI modes, public costs and outcomes, repeated taps, Auto and reconnect on both sides. |
| Priced ability badges | Run `node --experimental-strip-types tests/audit/abilityBadges.mjs`. Check costs, translated effects, both sides of the tap target and the exposed copy in a stack. Include wrapped double-digit counters and keyboard focus on Inspect in every locale. |
| Card shortcuts and repeats | Run `node --experimental-strip-types --test tests/ui/{cardIntent,counterExchanges,repeatAction}.test.ts` and `node --experimental-strip-types tests/audit/counterPayouts.mjs`. Check the board, selected card and right-click menu before and after a receipt, including the last counter on a duplicate. |
| Run controls | Run `node --experimental-strip-types tests/audit/runProgression.mjs` for both seats in every layout and language. Also run `node --experimental-strip-types tests/audit/runSequences.mjs` for deliberate clicks and taps during encounters. |
| Release validation | Follow the [release checks](deploy/README.md) for Rust, browser packaging, the schema upgrade and two-replica reconnects. Locally, `npm run build` checks card data, media and rulings and rejects [optional code in the opening script](COLD_LOAD.md#keep-optional-work-off-the-opening-board). Follow with `npm run test:assets` for native delivery and integrity checks against the generated release. |
| Card rule or legal choice | Follow the [card checklist](CARD_AUDIT.md#before-merging-a-card-change). Select the affected ruling files and [save and resume scenarios](CARD_AUDIT.md#live-match-tests). Use `npm run check:cards` or `npm run check:matches` for changes spanning those suites. Exercise acceptance, refusal, payment, hidden information and recovery for each affected branch. Inspect every change in the reviewed outcomes before regenerating evidence. |
| Recovery or replay | Compare uninterrupted play with a [restored decision](REPLAY.md#resuming-a-live-match). Choose the affected Rust checkpoint or archive tests. A signed answer must still pick the same action after the restored menu is reversed. Check rewind and playback from both seats. |
| Language or card names | Use [the translation guide](README.md#card-translations). Switch languages mid-decision. Compare the card, linked log entry, hint and accessible name. Check both faces, duplicate translated titles, hidden cards and a blocked action. Run `npm run audit:log` for log changes. |
| Interface or motion | Run the affected interactions on [all profiles](#responsive-ui-checks). Check interruption, repeated input and reduced motion. For performance changes, compare [first playable frame](COLD_LOAD.md#reproduce) and [board layout and paint](ui/table/MOTION.md#profile-changes) under matched conditions. |
| AI or hints | Choose `rust/ai` for bot decisions, `rust/sampling` for search and `tests/ai/hints.test.ts` for browser advice. [Replay fixed games](AI.md#checking-a-refactor) and compare choices when behavior should stay the same. For strategic changes use paired deals, report each seat separately and include new matchups. |
| Server or storage | Check [access and isolation](SECURITY.md), [save compatibility](REPLAY.md), [delivery](SERVING.md) and the [monitoring budget](monitoring/README.md#scrape-budget) where affected. Use the [hosted drill](rust/checkHosted.mjs) for initialization, upgrade guards, grants or cross-replica access. It creates a disposable cluster. |

[CI](../.github/workflows/production.yml) runs Rust tests with frozen recordings and disposable PostgreSQL. Node runs client tests, checks synthetic Rust views and packed media, builds the browser and drives an [external client](deploy/check-native.mjs) against the Rust image. For local validation use `npm run test:client`, `npm run test:rules` or `npm run test:server`. [`npm test`](README.md#development-checks) runs all three.

Use `npm run audit:log` for Rust transcript tests. Follow the [native board check](#native-board-check) for changes to the decoded log or receipt presentation.

For example, a change to secret bidding can run entirely in memory.

```sh
cargo test --locked --manifest-path rust/Cargo.toml -p trace7-ai --lib psi
```

For new stored fields, add a focused compatibility check to the reader that owns the format. See the [Rust recovery fixtures](rust/archive/tests/recovery.rs) and [checkpoint cases](rust/live/tests/recovery.rs). For metadata exported to browser bots, compare representative decisions using the served bundle. A change to AI hints alone does not require a rules audit, a database, browser automation or a responsive UI sweep.

For a change to a multi-step decision, run the [branch checks](rust/MANUAL.md#check-a-paused-decision). The native release suite runs the bounded pass in the existing recovery binary. Add a direct assertion for any charge, reveal or continuation that could be wrong both before and after a reload.

For a local refresh, run `npm run build:browser`, restart this checkout on port 4310 and verify the served build. This reuses the media and ruling data from a previous successful `npm run build`. If that data is missing or the catalog has changed, do the full build once. The refresh does not run the ruling tests or validate a release.

Run individual client tests directly with Node.

```sh
node --experimental-strip-types --test tests/ui/prioritySteps.test.ts
```

## Native board check

When a Rust projection or a browser reader changes, check their shared
contract. From the repository root, the release target is
`docker buildx bake -f game/deploy/ci.hcl native-tests`. For a focused
run after [setup](README.md#start), use a fresh directory and the private
PostgreSQL cluster from `game/` on Linux.

```sh
(
set -e
export TRACE7_WIRE_DIR="$(mktemp -d)" RUST_MIN_STACK=8388608
native_boards() {
  cargo test --locked --manifest-path rust/Cargo.toml -p trace7-server \
    --features native-metrics,native-push -- "$@"
}
native_boards native::matches::timeline::tests::printed native::matches::timing::movement \
  native::matches::transcript::tests::transactions native::matches::playback::detail::tests
unset DATABASE_URL TEST_DATABASE_URL
sh ./postgres start >/dev/null
native_boards --ignored queued_start_answer_survives_delivery_and_cold_watch_for_both_seats
NODE_ENV=production node --experimental-strip-types tests/checkNativeViews.ts "$TRACE7_WIRE_DIR"
)
```

Keep all captures local and synthetic. The test binary writes compact
boards for each seat, public observers and full-access observers. The
[browser check](tests/checkNativeViews.ts) reads pushes and watch replies
with the live decoder. It validates required messages, action keys,
private decisions, event links and replay receipts. It also renders
the React decision panel and the notice a waiting player sees. An
independent socket test checks delivery and a cold watch on another
replica. Missing perspectives or decision families fail the check.

The [consistency check](rust/server/src/native/matches/timeline/consistency.rs)
checks every single offer at these checkpoints, including the alternatives
the script leaves untouched. It reverses the menu and verifies the signed
command and observed terms still agree. It also compares the displayed
choice, the saved command and the replay at the same parent. For independent
outcome and restore checks across the catalog, use the same native server
test executable as `TRACE7_VIEW_DRIVER` and run these scripts from `game/`.

```sh
node --experimental-strip-types rust/rules/causes.mjs
node --experimental-strip-types rust/rules/timing.mjs
node --experimental-strip-types rust/rules/check.mjs --all-fields --extended
node --experimental-strip-types rust/rules/sweep.mjs --history
```

Set `TRACE7_TRANSITIONS=1` on the last two commands to branch at each
interactive decision. For every sibling, compare direct play with signed
submission after reopening the parent. Include the queue, journal, both
seat views and next menus. Execute the same choice once more with recording
off. Compare both menus and boards, including the exact result. A silent
simulation has no new subroutine journal or private cause attribution.
Compare staged picks, the recommended split
and automatic payment with equivalent reviewed funding when available.
Reopen each alternative that stops for an instruction's answer. Check
both seats' choices and projected boards and read the same position in
playback with both menus disabled. Include the grouped and reviewed paths.
At the same parents rebuild the interactive menu under manual and Smart
policies. Sign it in reverse order. Compare each live step through timing
configuration and settlement with a silent scripted step and a separately
owned simulation. Check the recorded action, next decision, both seats and
their menus. A trace line counts ordinary branches, reviewed payments, split
bills, grouped picks, ordinary branches that suspended, manual branches and
Smart branches, in that order.
The native wire export runs these checks
on the transaction fixtures in CI. The catalog walk samples positions.
It cannot establish reachability or correctness of every card combination.

A field or choice can be consistent everywhere and still implement the
wrong rule. Include explicit results such as a surviving copy, a refused
payment, the balance after a charge or which ice rows actually fired.
Exercise grouped choices through their own controls and recovery tests.

Extend the Rust fixtures when adding a new decision. Include both seats,
a restored checkpoint and any private or interrupted states. Add the
message fields to the [caption visitor](engine/recordedMessages.ts)
and check conditional fields before the UI can substitute a fallback.
Server rendering cannot exercise pointer, keyboard or layout behavior.
Use the responsive checks below for those interactions.

## Responsive UI checks

Run Chrome profiling in the background. The [gameplay benchmark](bench/play.mjs) uses headless Chrome and verifies hardware compositing and rasterization. Keep offscreen results separate from display measurements. Only opt into a visible window when the person using the machine requests it.

For every UI change, walk through **each affected interaction** in Chromium and WebKit at the 35 sizes below. Use touch for phones and tablets, and pointer and keyboard for desktop. Repeat in Chromium with the eight display and safe-area overrides. Check all ten iPhone Duo sizes as ordinary windows too, since the browser may report no fold.

| Layout | CSS viewport sizes |
| --- | --- |
| [iPhone Duo](https://webkit.org/blog/18486/webkit-features-for-safari-27-1/) | 382×580, 382×618, 594×368, 594×406, 669×867, 669×902, 951×585, 951×620, 385×571, 385×609 |
| Flat foldables and square windows | 600×600, 660×660, 660×659, 740×760, 760×740, 800×800 |
| Other phones | 320×568, 568×320, 375×667, 667×375, 390×844, 844×390, 932×430, 812×320 |
| Tablets and windows | 540×720, 720×540, 768×1024, 1024×768, 820×1180, 1180×820 |
| Desktop | 1280×600, 1280×720, 1366×768, 1440×900, 1920×1080 |
| Chromium with mouse and touch | 1440×900 twice, with the mouse primary and with touch primary. Both report two touch points and support mouse hover. |
| Chromium display features | Side by side at 1114×720 and stacked at 720×1114 with a 34px hinge. Repeat with a zero-width fold at 951×585 and 669×867. |
| Chromium safe areas | 47px on both sides and 21px at the bottom at 844×390, 667×320 and 933×392. 47px at the top and 34px at the bottom at 390×844. |

Try both **Preferred hand** settings in square, landscape and unfolded Duo matches. Resize from the cover to the inner screen and back with a decision or dialog open. Check that actions stay in the chosen corner at 660×660 and 660×659. Include horizontal scrolling, keyboard focus, a crowded board and a translated decision with long labels. At 594×368, 600×600 and 951×585, check the source, first and last choices together. With a reported fold, check both hands without moving anything across the hinge. Verify that recent moves yield space to a long decision and that the full log still opens.

Use the [shared Playwright runner](tests/audit/responsive.mjs) for new walkthroughs. The [replay example](tests/audit/replaySharing.mjs) checks the sharing dialog, rotation, move links, guest access, reload and revocation. Run it from `game/` with Playwright, Chromium and WebKit installed. The [server harness](tests/server/testServer.ts) opens a disposable PostgreSQL schema and starts the release binary from `CARGO_TARGET_DIR` or the default `rust/target`. Set `TRACE7_SERVER` to select a specific binary. For external installations set `PLAYWRIGHT_MODULE` to the module entry point and `CHROMIUM` and `WEBKIT` to the corresponding executables.

```sh
npm run build
cargo build --locked --release --manifest-path rust/Cargo.toml -p trace7-server --bin trace7-server
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types --test tests/audit/replaySharing.mjs
```

Call `responsive(name, walk)` with the interactions for the feature you changed. Each layout gets its own server and disposable database schema. Use `open(path, peer)` for a signed-in player, `open(path)` for a guest and `press(locator)` for taps or clicks. Pass a locale as the third argument to `open` to set the initial language. An optional fourth argument, `beforeNavigate(page)`, can intercept the first connection without reloading. Set `WALK_WORKERS=1` to run the live profiles serially. The runner checks the viewport and display overrides. Include assertions for the visible result and layout of your own controls. Keep the sizes here and in the runner in sync.

The two mixed-input runs bring the total to 80. In both, `press` clicks with the mouse and `mixedPrimary` identifies the primary device. Check that moving the mouse still reveals controls and previews. For a hand card, check both its lift and the matching preview. To switch inputs in the same session, use Chromium’s `Input.dispatchTouchEvent` and then move the mouse again. Enabling Playwright’s `hasTouch` here would turn off mouse hover.

- Start with the built game and isolated test accounts. [Mute browser audio](tests/audit/muteAudio.js) before loading the page. Use real taps and clicks, and verify the result of each action. Include the relevant signed-in, guest, empty, error and permission states.
- Turn the same session sideways and back with a selection or dialog open. Check that state survives, text wraps, and controls stay reachable after scrolling. Check focus, dismissal and the return path. For navigation changes, also open a link in a fresh tab, reload it and try Back and Forward.
- Inspect short landscape screens, safe areas and both hinge orientations. Check for horizontal page overflow, covered controls, controls under a notch or hinge, and dialogs that spill across panes. Use screenshots to investigate any failures.
- Verify the emulation itself. In Chromium, set `displayFeature` and `devicePosture` together in `Emulation.setDeviceMetricsOverride`. Check the appropriate `horizontal-viewport-segments` or `vertical-viewport-segments` media query after navigation. Use `Page.captureScreenshot` for these cases, since a Playwright screenshot can clear the fold. Check safe-area values through CSS `env()`.
- Record the screens, interactions, browsers and exceptions in the dated results below. Identify emulation and any gaps in physical device coverage.

## Results since build 268

### Copy choices, modes, click receipts and repeated inputs · January 1, 2027

Start with a pair of decisions that look the same. Change one fact that
matters to the rules, then change only the display order or caption.
Check the choices **and** the consequence after the next decision.

| Family | Independent outcome |
| --- | --- |
| [Smart bypasses](rust/rules/src/interchangeable.rs) and [suspended runs](rust/rules/src/run/tests/lifecycle.rs) | Reverse the permanent and temporary copies. Choose either, decline just one or decline both. At run or turn end check the surviving copy and its power. Repeat through a save with Smart and manual timing. |
| [Reconstructed games](rust/sampling/src/worlds/tests/continuations.rs) | Change seats, re-rez the ice or start another run. Check which installation the Runner remembers, the exact order of granted rows and where a previously assigned program can be used. |
| [Automatic and chosen modes](rust/cards/src/modes/permutations.rs) | All 288 display permutations of 15 menus preserve the automatic reward, remaining choices and thresholds. Check the first five Horde rewards and both sides of the Privileged Access threshold in play. |
| [Answers](rust/server/src/native/matches/timeline/consistency.rs), [clicks](rust/rules/src/run/tests.rs) and [puzzles](rust/server/src/native/matches/puzzles/solution/menu/portable_tests/commitments.rs) | Check the charge, refusal, first-spend observer and refund separately. Compare a bypass price, a penalty, a click lost as a trigger cost and an ordinary spend. Check both seats' receipts and the saved choice. |
| [Repeated inputs](rust/rules/src/terms/repeat.rs) and [browser controls](tests/ui/repeatAction.test.ts) | A payout can leave the same unit price. Reinstallation, a new encounter on the same ice, changed consent, a second matching source or a stale key must stop the repeat. |

Run `TRACE7_TRANSITIONS=1 npm run check:cards` for all offered siblings
at each sampled decision. Compare restored signed play, direct play,
the other seat's preferences and recording off. Add `--history` to
`rust/rules/sweep.mjs` to verify both seats' event references.
The catalog pass covered 2,709 prints and 24,893 seat events. The paired
AI comparison found no changed play traces in 32 deals with either seat
swapped. The targeted cases above exercise differences that those deals
can miss.

The copy, repeat, trace and receipt passes each covered 45 Chromium
and 35 WebKit profiles with both hand settings, short landscape phones,
safe areas, mixed pointers and all Duo layouts. Across them, 3,855 signed
actions and 960 full-log receipts passed. The separate
[network test](tests/audit/rapidActions.mjs) passed all 80 profiles.
An initial 385 × 609 miss did not recur in ten instrumented attempts.
The two buttons were eight pixels apart. Keep independent gestures
outside the accidental-tap interval while holding the first request
of each burst. All layouts used emulation. No physical devices were tested.

### Score checkpoints, activation prices and puzzle decisions · January 1, 2027

Check the state at the **first decision** and at completion. Agreement
between two drivers cannot establish that a price was due at that step.

| Boundary | Independent checks |
| --- | --- |
| [Victory](rust/rules/src/result.rs) | At seven points, blank The Black File with Klevetnik. Both seats see the win before another action. Compare six points, decline and a different target. Test [tax suppression and simultaneous goal changes](rust/rules/src/current.rs). No new agenda receipt appears when an existing restriction expires. |
| [Activation](rust/rules/src/terms/tests.rs) | Classify the first instruction of each ability on every print. For a click and four credits, check both debits, the use mark and zero new counters before choosing an agenda. The placement retains the action after restore. [Self-trash](rust/rules/src/run/tests/upgrades.rs) permits Ob to install a new target. Compare accepting and declining. |
| Payment inputs | Check zero, maximum and intermediate X before the ice selection. Compare ice that agree and disagree on a [suggested amount](rust/rules/src/test_support/board/ice_choices/breaker_amounts.rs). For a private reveal, check distinct point values and two copies with the same price. Preserve the [unpaid decision](rust/live/tests/recovery/interruptions.rs) when reconstructing the older archive. |
| [Setup hosts](rust/rules/src/puzzle/position/attachments/editor.rs) | Compare Rust placement with the checked-in capability table in both directions. Exercise the [picker](tests/puzzles/hosting.test.ts) with NetChip in either rig order, Awakening Center with a nested Runner card, and ineligible or full hosts. |
| [Reply conditions](rust/server/src/native/matches/puzzles/condition.rs) | At the actual opponent stop, evaluate the whole expression, including children after the first decisive answer. Distinguish a host with only a held card, one with an installed child and a missing host. Keep the author preview out of solver views. |
| [Simulated copies](rust/sampling/src/worlds/tests/continuations.rs) | Compare Flame Out spent this turn with an unspent bank. Check The Class Act after an earlier draw. Repeat after restoration and rebinding. Require the actual resulting discard or draw, even when the menus match. |

Run `TRACE7_TRANSITIONS=1 npm run check:cards` from this directory for
the [sibling sweep](rust/server/src/native/matches/timeline/transitions.rs).
The independent inventory checks include winning scores, and paid
instructions check the intermediate debits in ordinary, restored signed
and recording-disabled play. Run the Rust workspace tests for the
remaining rule, simulation and recovery cases. Use the normal browser
matrix for both hands, all Duo layouts, mixed input and translated text.

### Access evidence, attachments and draw reactions · January 1, 2027

Run the [signed scripts](rust/rules/check.mjs) with `--extended --all-fields`
and the [catalog](rust/rules/sweep.mjs) with `--history`. Set
`TRACE7_TRANSITIONS=1` for the [sibling checks](rust/server/src/native/matches/timeline/transitions.rs).
They resolve visible puzzle addresses in both directions, change the set
of answers under a question and check hand disclosure against the actual
grants. Keep the [recovery corpus](rust/live/tests/recovery/first.rs) in
the check. Its access-fee decision has the installation in the pending
question even when it lacks a previous visit.

- **HQ and R&D**. Access Eli on Awakening Center, then the central card.
  Only the actual hand or deck card becomes central knowledge. Test an
  upgrade in HQ, an operation in R&D, bottom and set-aside reads, an
  intervening shuffle and identical copies. Compare recording on and off.
  A child Snare! prompt retains the Runner's link to the active copy. The
  public psi contest has one anonymous reference for both bids and result.
- **Placement**. Exchange Mother Goddess with a rezzed Bioroid. Lose the
  donor and restore. The installation survives, a fresh exchange fails
  and Ice Wall cannot enter. Sample four worlds from each seat. Load a
  two-unit program on either of two NetChips in either order.
- **Draws**. After a Corp draw, take or decline Raman Rai's swap. Only
  accepting costs a click. In both timing modes, allow Bug to reveal
  just the resulting card for two credits. Declining costs nothing and
  reveals nothing. Check the separate batch decision, departure and
  reentry, and a simultaneous draw with reactions for both seats.
- **Puzzles**. Resolve each of Madani's two identical held programs by
  address. Spend three credits once and leave the other program on its
  host. Replay the chosen rez payment when an alternative appears. For
  Archer, verify four credits plus exactly the chosen additional cost.
  Passing keeps both cards and all credits. Mix v1 and v2 branches and
  exercise a conditional answer just below and at its price. Check each
  branch’s visit counts after saving and rewinding.
- **Mixed attachments**. Play a Runner and a Corp condition on the same
  Connection. Check both seats against the table and a sampled branch.
  Film Critic must offer to host the first agenda. After acceptance it
  cannot host a second until collection. Spending two clicks leaves the
  condition on the host. A stored operation grants no active text.

The Film Critic follow-up exercised 28 signed sequences (405 actions).
The same browser profiles passed 1,310 additional submissions across
both hands. These checks used paced inputs on synthetic Table mounts.
They include an empty slot, a full slot, refusal and collection.

The Table checks submitted 2,445 signed choices across 45 Chromium and
35 WebKit profiles. Both hands, all ten iPhone Duo sizes, short landscape,
fold and safe-area overrides, rotations, mouse, touch and Enter passed.
Eight additional crowded boards exercised scrolling, the full log and
returning to the reaction. These were synthetic native positions in a
bundled component with intercepted requests. Native tests cover authoring,
save, reopen and playback separately.

### Hosted cards, granted plays and turn state · January 1, 2027

Run the native server suite with `TRACE7_WIRE_DIR` pointing to an
empty, private directory to check every recorded decision in the suite.
The default server test run skips the capture hook. Include the
[private supplies](rust/rules/src/held.rs) in this check. Mako keeps
the first named card through a save and takes four distinct remaining
names. Ayla's set-aside group keeps its original source across an
identity change. Check the physical copies, both seats and the absence
of a second retrieval through the new identity.

In a Reign and Reverie opening, return two of six cards, keep both hands
and play Rebirth. Switch from Ayla to Smoke. The four remaining cards
stay set aside after reopening. They share no action with Rebirth, which
is removed separately. Across the same 80 profiles as the breach test,
320 inspections through the two seats showed four card faces to the
Runner and four backs to the Corp. The writer produced the same seat
views as the reader fixture before play, at the choice, on completion
and after reopening. The browser harness supplied local action keys.

For [a hosted installation](rust/RESOLUTION.md#where-a-card-is-installed),
test the location the instruction actually names. Eli on Awakening Center
is in the root and does not protect the server. The earlier Project
Yagi-Uda example below depends on the incoming ice. [Ice Wall fails,
Viktor fits](rust/rules/src/corp_extra/selection/tests.rs). Check the
host after reopening and allow the Runner to jack out just once. For
Tenma Line check both selection orders, a single partner, incompatible
hosts and what the choosing seat can know.

[Accessing the guest](rust/live/src/manual/save/step/tests/positions.rs)
leaves a choice about the host. Trashing the host first removes the guest
from the remaining accesses. In contrast, [Light the Fire!](rust/rules/src/run/tests/roots.rs)
blanks both and trashes both directly. Check the source of each trash.
Count the Center, its hosted ice and a protecting ice in Self-destruct's
trace, excluding the cost. Check that a hosted card in R&D's root does
not appear as a draw from R&D in the access history.

Check [granted plays](rust/rules/src/corp_extra/tests/grants.rs) with
the exact funds and one credit short. A granted Blue Level Clearance
costs 2 credits and one extra click. With Synchrocyclotron it costs
2 credits and zero clicks. Declining leaves the operation in HQ.
Check [both recordings](rust/server/src/native/matches/puzzles/solution/menu/portable_tests/grants.rs)
and a [follow-up run](rust/server/src/native/matches/puzzles/solution/menu/portable_tests/commitments.rs)
whose bypass depends on the prior encounter. A changed ice invalidates
acceptance. Declining still works.

Test [reconstructed positions](rust/sampling/src/worlds/tests/continuations.rs)
by playing the next instruction. A spent first draw on the Runner's turn
must stay spent after a rez. A resolved draw batch must not reopen, and
a deferred click loss waits for its own turn. Check both legal and
impossible [attachment graphs and suspended batches](rust/rules/src/state/integrity.rs).
With transition checks enabled, 264 scripts covered 4,824 seat views
and 13,221 alternatives through restore. All 2,709 prints, including
the separate Heist entries, covered 24,968 views, 24,893 seat events
and 109,152 alternatives. These counts measure breadth. Use the
specific outcomes above to check the rules.

The two responsive checks each passed 45 Chromium and 35 WebKit
profiles, including short landscape, both hands and every Duo layout.
The swap and grant checks matched 1,920 moves. The breach checks
matched 2,400 moves and identified 480 hosted accesses. From 10 credits,
trashing World's Plaza for 5 left only Expo Grid to access and ended
with 5 credits. A rapid second tap in the folded layout was ignored
by the double-tap guard. The paced retry passed. These checks used
English and German browser emulation with native fixture responses.

The standalone coverage run matched 3,772 deck pairs, 21 story openings,
9 lessons and all 54 puzzle inventories. The paired driver checks
installed locations through the same rules queries as the game. With
seed `scope-479`, the 24 advanced and sparring deals matched the
`c67e0e7f5` panel byte for byte, with no fault or cap in any arm.
This checks regression on those deals only.

### Installed cards, turn results and recorded decisions · January 1, 2027

Check the [location rules](rust/RESOLUTION.md#where-a-card-is-installed)
with both an empty and an occupied protecting row. With only Ice Wall
in HQ, Project Yagi-Uda cannot select ice on Awakening Center. If
Enigma protects the same server, only Enigma qualifies. Moving the
Center preserves its child.
A [hosted asset accessed outside a normal breach](rust/rules/src/test_support/board/roots/access/hosted.rs)
can instead be swapped onto that same host if it accepts the replacement.
Check acceptance, refusal, sibling order, counters and the hidden face
on both sides of a save.

The [turn checks](rust/rules/src/turns/facts/tests.rs) cover an extra turn,
last-turn trash versus theft, a lost first rez, a final credit decision
and an earlier encounter before Scrubbed. [Simulated decisions](rust/sampling/src/worlds/tests/continuations.rs)
check that a third qualifying action refunds exactly one click, conditional
grants survive or stop simulation, and changing the opponent's secret
campus does not change sampled deals. [Recorded answers](rust/server/src/native/matches/puzzles/solution/menu/portable_tests/commitments.rs)
distinguish a proposal from a fixed price and the damage agreed at activation.

[Transition checks](rust/server/src/native/matches/timeline/transitions.rs)
now validate [physical copies](rust/rules/src/state/integrity.rs) in
direct, signed, scripted, simulated and unrecorded branches. Check that
new copies have a valid source, count a detached payment once, and
exclude the temporary face used for an encounter. An identity exchange
may replace the Runner identity. Losing an unrelated copy still fails.

The [signed scripts](rust/rules/check.mjs) covered 264 games, 4,824
seat views and 13,221 alternative moves through reopen. An independent
walk of all 2,709 prints covered 24,968 seat views, 24,893 seat events
and 109,152 alternative moves. Both used `TRACE7_TRANSITIONS=1`.
In a separate mixed-version check the previous release and the new
reader alternated at the first encounter and after playing Scrubbed.
Both seats kept the original disclosure and Enigma had strength 2
on the second encounter in either direction.

The 24 matched deals against the policy from `a842f5473` used both
advanced and sparring decks. Baseline, Corp change and Runner change
each finished without a cap or fault. No moves changed in this sample.
Use the directed [counter example](rust/ai/src/corp/tests/combo.rs)
to distinguish a winning score that needs a hosted donor. The small
panel does not estimate playing strength.

The writer reran the panel after updating the baseline's construction
of a prospective ice host to the typed position. Each arm made the
same moves on all 24 deals. The focused [price](rust/ai/src/runner/passage/tests/replies.rs)
and [host tests](rust/ai/src/runner/rig.rs) check the actual amounts
and legal breaks when protection and hosting differ.

To check [hosted ice](rust/rules/src/run/tests/subroutines.rs), use two
unrevealed bioroids on one upgrade. A mark can select either. A price
adjustment can count both. An ability asking for ice protecting this
server can select neither. Check the exact selected copy and host after
a save, including paid movement and a declined rez. In a recording,
keep the install proposal separate from any agreed price, including the
zero paid for [the selected host](rust/server/src/native/matches/puzzles/attempt/shortcuts.rs).

The built client completed 1,920 signed submissions in 45 Chromium
and 35 WebKit profiles with both hand settings, including short
landscapes, all Duo layouts, safe areas, resize and mixed input.
Boomerang, Femme Fatale and Infiltration distinguished siblings
without revealing hidden names. Project Yagi-Uda and Reshape offered
only eligible slots. All targets stayed reachable with vertical
scrolling on short phones and the split 951×585 fold. These checks
used synthetic native views and a simulated socket on loopback.
They did not exercise physical devices or live accounts.

### Smart timing and installs from Bling · January 1, 2027

The [approach cases](rust/rules/src/test_support/board/run_cases/approach/runner.rs)
start with an empty grip. A program on Bling opens Arissana’s window.
Pass before the Corp rezzes the ice, reload after the rez and install
the same copy before the encounter. An unaffordable program or an
event alone gives no pause. With a card in the grip, the existing
[bluff check](rust/rules/src/test_support/board/run_cases/approach.rs)
keeps the timing identical with and without a legal program.

The [optional choice check](rust/cards/src/economy.rs) covers both ways
of passing for free, a priced decline and choices that do something
immediately or later. The [Runner scenarios](rust/ai/src/runner/fixtures/actions/development/engines.rs)
check that installing from Bling leaves the grip available to take
damage. They also check that a discount on a stored card never applies
to another copy with the same title.

With the same rules on both sides, 224 Smart deals and a 48-deal manual
subset ran with the previous AI and with each seat changed separately.
All 816 games finished. Changing the Corp alone left every move unchanged.
Changing the Runner altered 57 Smart games and 10 manual games. The Runner
won six more and lost six more with Smart timing. No manual winners changed.
With the new hosting decision on both sides, the install changes alone
affected four Smart games. Three used a program from Bling during a run.
The fourth declined a purchase with a tag and too few cards in the grip
to survive retaliation. This small sample does not establish a change
in playing strength.

All 133 focused rules cases, the free decline check and 322 AI cases
passed. The local release preview opened and closed in 45 Chromium and
35 WebKit layouts, including short landscape phones and all ten iPhone
Duo sizes in each engine. The checks rotated through English and the
12 translations and reached both bullets. Physical devices were untested.

### Run ownership and delayed breaches · January 1, 2027

Use the [lifetime inventory](rust/RESOLUTION.md#which-lifetime-owns-a-fact)
and the [breach timing examples](rust/rules/src/run/tests/breach_timing.rs)
to distinguish reaching a server from breaching it. Check the run result,
the chosen server and the balance separately. The [two possible orders](rust/rules/src/run/tests/routes.rs)
after stealing Clone Retirement in Archives lead to HQ, HQ, R&D or
HQ, R&D, HQ. Both finish once with one point and one bad publicity.
Ending a run in HQ prevents a pending R&D breach. Preventing a steal
alone still permits Imp, while Pinhole Threading protects the agenda
against both actions for that access.

The [signed scenarios](rust/rules/check.mjs) checked 248 games, 4,594
seat views and 12,893 offered actions through restore. The separate
catalog sweep covered 2,709 prints, 24,968 seat views, 24,893 seat events
and 109,152 offers. Both passes used the transition checks. These counts
measure consistency. The expected cards, payments, declines, private
choices and parent returns are checked in the individual cases.

The [checkpoint tests](rust/live/tests/recovery.rs) exercised 60 roots,
256 actions, 943 replies and 314 stale choices. A separate mixed-version
test paused after stealing Clone Retirement with another R&D access due.
Switching between the reader and writer at that access or the subsequent
HQ access produced identical views for both seats and a single point.
The [payment cases](rust/server/src/native/matches/timeline/storage/payment_tests.rs)
check the accepted terms, manual funding, stale operands and playback.

The ruling audit covered 1,399 rows with 914 assertions for 903 outcomes,
six existing exceptions and no missing rows. Paired AI checks against
the integrated reader used 16 deals across four matchups, replayed with
each seat changed separately. No faults, turn caps or winner changes
occurred. One Corp sequence changed and no Runner sequences changed.
This small comparison does not estimate playing strength.

### Installing during a run · January 1, 2027

The [Bling cases](rust/rules/src/test_support/board/rig_rulings/vantage.rs)
check an empty grip, a matching copy in the grip, a card hosted elsewhere,
optional payment and the only affordable installation host. Reopen the
choice after an earlier installation changes the available cards. The
43 focused rules cases passed.

The [encounter test](rust/ai/src/runner/fixtures/actions/allocation.rs)
plays through a tag, an optional Connection install and a paid ice trash.
With only two credits, the Hard Runner can decline or install for free.
An extra credit in the pool or on the run lets it pay for both actions.
In 240 Smart and 80 manual paired deals, changing the Hard Runner or Corp
separately left every winner unchanged. No game reached the decision limit.
Three additional deals selected for missed ice removal recovered the
follow-up. These examples are separate from the comparison.

All 179 focused AI checks passed, including the loop guard. Both release
bullets appeared under Highlights in all 45 Chromium and 35 WebKit layouts
using a simulated combined release greeting. The checks opened and closed
the dialog and reached both bullets, rotating through English and the 12
translations. After an initial WebKit timeout at 594×368, both full WebKit
reruns passed, including one with a direct connection to the local server.

### Translated identity reminders and puzzle controls · December 31, 2026

The [language check](tests/checkLanguages.ts) visits every public identity
face, including compact, owner and passive text and nested server labels.
The [puzzle walkthrough](tests/audit/translatedPuzzles.mjs) switches languages
on a live decision and measures word fragments in the loaded font. At
1366×768 the old layout split both **Indices** and **Recommencer** in French
without overflowing either button. Both now fit. The middle label wraps
between words.

The walkthrough and two supplementary live checks each passed 45 Chromium
and 35 WebKit profiles, including short landscape phones, all ten Duo sizes,
folds, safe areas and mixed input. Coverage included all 12 translations at
1366×768, both hand settings, resizing with hints open, inspecting identities,
undo, restart and leaving a finished puzzle. A player named Architect kept
their handle through a room invitation, play, chat, Home, results and history.
The [seat tests](tests/ui/seatBoards.test.ts) also cover guest labels and
solo difficulties. These were emulated layouts using synthetic accounts.
No physical phone was tested.

### Run effects, install destinations and payments · December 31, 2026

Use the [lifetime inventory](rust/RESOLUTION.md#which-lifetime-owns-a-fact)
to choose a test for each rule. The [signed paths](rust/rules/check.mjs)
check public strength and exact balances in both seats under Smart and
manual timing. Buying the boosts in Archives or later in HQ leaves 19
credits after both extra encounters. Reinstalling IT Department leaves
Ice Wall at strength 4. [Nested stops](rust/rules/src/run/tests/lifecycle/interrupted_stop.rs)
check the Corp's hand, both answers and the identity of the returning run.
The [install tests](rust/rules/src/corp/install/tests.rs) replace the first
asset and verify the next installation still goes to the same remote.

The recovery suite passed 120 cases. The additional three-decision search
checked 6,852 replies across 60 starting positions, including 97 declines.
All 228 scripted games matched through restore across 4,022 seat views and
12,250 offered actions. The separate catalog sweep covered 2,709 prints,
109,152 offers and 24,893 seat events with their references. These counts
measure consistency. Use the individual outcomes above to check the rules.
The ruling audit covered 1,399 rows with 914 assertions for 903 outcomes,
six existing exceptions and no missing rows. All 1,380 standard server tests
and 334 isolated PostgreSQL tests passed.

The [transition checks](rust/server/src/native/matches/timeline/transitions.rs)
change funding and the request to review the next program separately, then
change the timing policy as a whole. A free install still works after a
funding change. A free program consumes the review request even with no
programs to replace, so changing that request requires a fresh choice.
Run the server tests with `TRACE7_TRANSITIONS=1` to include the transcript
branches that the release job exercises while exporting boards.

The [forecast tests](rust/ai/src/runner/passage/tests/strength.rs) measure
the first purchase, its expiry and the price after a bypass. The matched
comparison used four rounds of spar-hb and adv-jinteki against spar-shaper
and adv-anarch, seeded with `effects-466`. Both seat substitutions preserved
the traces from all 16 deals. This small sample checks for regressions.

The browser decoded 29,223 boards and 41,211 replay moves from 571 Rust
tests. The [wager checks](rust/server/src/native/matches/puzzles/solution/menu/portable_tests/bids.rs)
distinguish a sealed stake from the free guess. Mounted replay and puzzle
logs passed 45 Chromium and 35 WebKit emulations in both English and German.
These included short landscape, all ten iPhone Duo sizes, both action hands
and resizing the cover screen. Check the move selected by seeking, the
inspected card and the board control. These runs used synthetic moves.

### Translated prompts and compact log · December 31, 2026

A page tool can move a whole phrase, including the glossary buttons and
card names, into a new parent. Wrapping just the text nodes misses this
case. When a sentence changes, replace its block and keep the surrounding
panel and controls mounted. The [translated board walk](tests/audit/translatedBoard.mjs)
groups the links in an install prompt before picking a destination. It
also groups a card play before the next opponent action replaces it in
the compact log. Check the German caption, keyboard focus and full log.
Portrait phones use the turn trail instead.

Both hand settings passed 45 Chromium and 35 WebKit emulations, including
short landscape phones, all ten iPhone Duo sizes, folds, safe areas and
mixed input. The full caption appeared in 59 profiles. Separate checks
covered a language change with the prompt open, cover to inner screen
and back, and the release preview in all 13 languages. The tests simulate
the page edits. They do not identify the original tool or cover physical
devices.

### Runner costs, encounter results and recorded choices · December 31, 2026

[Signed scenarios](rust/rules/check.mjs) specify the permitted first actions,
the cost of running later and the derez choices against empty ice. Both seats
agree after a restore in Smart and manual timing. [Encounter tests](rust/rules/src/run/tests/programs/selective.rs)
check a split break, a new row and a fresh installation of the same program.
[Nested encounters](rust/rules/src/run/tests/lifecycle.rs) return the outer
award even on the same ice. [Strength tests](rust/rules/src/run/tests/programs/duration.rs)
check the first increase, simultaneous grants in either rig order, detachment
and the duration printed on the granting card.

The [commitment tests](rust/server/src/native/matches/puzzles/solution/menu/portable_tests/commitments.rs)
check the actual balances after the click and after target selection, a free
run, changed tolls, tag removal, refusal and two different copied abilities.
The [browser test helper](rust/server/src/native/matches/puzzles/solution/wire_tests.rs)
accounts for the implicit click on a basic run or play. The writer passed
277 focused tests and 175 isolated database checks. The build passed 6,212
rules, 22 format and 1,373 standard server tests. The ruling audit verified
914 assertions for 903 outcomes and 1,399 rows, with six existing exceptions
and no missing rows.

The frozen recovery suite passed 120 tests with two optional probes ignored.
Its paid derez archive stores the rezzed ice and individual broken rows,
so the test checks those saved facts before resuming the committed instruction.
All 54 published puzzles and 60 signed socket checks passed. Ten release asset
checks passed.

The puzzle reader `6c327e1a2` preceded recording the exact instruction.
The checkpoint reader `56f527193` accepted the new attribution while still
producing the older encounter shape. Its 6,200 rules tests, 1,373 standard
server tests and 120 frozen recovery checks passed. Both the reader and
writer test returning from a nested encounter on the same ice. The writer
also verifies that the reader requirement disappears after the run.

The transition walk checked 11,782 alternatives in 218 scripts and 3,684 seat
views. The catalog walk visited 2,709 prints, exercised moves on 1,690 and
checked 24,893 events. The [native board check](#native-board-check) covered
29,159 boards, 41,115 replay moves and 14,729 panels. These checks supplement
the expected outcomes above. They cannot prove every interaction is correct.

On a reopened encounter with Enigma, the same Gordian Blade offered its own
run boost and Dedicated Processor's encounter boost. Both signed buttons
submitted the expected command once for each hand setting on 45 Chromium
and 35 WebKit profiles, including the Duo layouts and short phones. All
320 selections passed with emulated input, German and a rotation through
all locales. WebKit used software rendering. No physical devices were tested.

All 2,462 AI tests passed. The [forecast cases](rust/ai/src/corp/tests/contest.rs)
check click, credit and grip thresholds. Against the policy at `53dd2ae54`
on the same rules, the baseline and each single-seat substitution finished
the same 16 deals with two Corp and 14 Runner wins each. No changed traces,
faults or turn limits in 48 games. This small panel gives no strength estimate.

### Copper stripes and full blue tint · December 31, 2026

The new styling matched the approved preview pixel for pixel on an idle
desktop board and with Rez controls visible on desktop and phone.
Both seats passed the facedown marker walkthrough below on all 45 Chromium
and 35 WebKit profiles, including all ten iPhone Duo layouts and short
landscape phones. This included rez and derez animations, counters,
hosted cards, previews, Archives, the Field Guide and 240 rig drags.
WebKit used mouse input for drags. All profiles were emulated.

The 46 focused tests, release note history, `npm run check` and
`npm run build:browser` passed. The restarted local server served both
browser files at their expected hashes.

Compared the fade at `56f527193` with the copper stripe and 40% blue tint
using the six-server Chromium setup below. Each viewport had two batches
of five fresh pages per style, alternating order and reversing the starting
style in the second batch.

| Viewport | Median first render, fade → copper | Median update, fade → copper | Median paint per update, fade → copper |
| --- | --- | --- | --- |
| 1440×900 | 222.1 → 231.2 ms | 17.35 → 17.05 ms | 1.95 → 1.88 ms |
| 390×844 | 213.4 → 212.4 ms | 11.70 → 11.70 ms | 1.46 → 1.44 ms |

Desktop first render varied by batch. Copper took 16.1 ms longer in the
first and 3.4 ms less in the second at the median. Neither style repainted
in any of the 40 idle samples.

### Facedown card markers · December 31, 2026

Both seats passed a local table walkthrough on 45 Chromium and 35 WebKit
profiles, including all ten iPhone Duo sizes, short landscape phones,
folds, safe areas and mixed input. These were browser emulations.
With reduced motion and both hand settings, the stripe met the eye on
upright cards, sideways ice and exposed roots. The Runner saw sleeves.
Tapping or clicking the ice sent the expected rez command. Its strength
replaced the eye. Both seats could open and dismiss hosted cards, and
desktop hover previews kept the original colors. The walk included
German decisions on selected profiles.

With motion enabled, all 80 profiles showed the previous stripe and eye
during both rez animations. An immediate derez restored the marker.
Switching views cleared the animation. Derezzed ice kept its counters
and hosted card, with **Seen** on the Runner’s sleeve. Simulated touch
holds opened an untinted preview without playing the card.

On the same profiles, opening Archives showed the marker on only the
facedown copy for the Corp and a sleeve for the Runner. The Field Guide
example switched from facedown to rezzed ice and back for both seats.

The drag walkthrough covered a facedown program, a faceup program and
the opposing sleeve. The card followed the pointer and released without
issuing a game action. Chromium used touch input on handheld and mixed
profiles. WebKit used mouse input for the drag at each viewport size.

All 46 card stats, board change and duplicate grouping tests passed,
along with the release note history check, `npm run check` and
`npm run build:browser`. The local game served the rebuilt stylesheet
and script at their expected hashes.

Compared the single CSS overlay with the old border at `6c327e1a2`
on six remotes with 12 facedown cards in headless Chromium. Each size
used five fresh pages per version in alternating order. First render
includes local image decoding, fonts and two animation frames. Updates
measure synchronous rendering through layout for 30 changes per page
after six warmups, cycling between the board, approach and rez.

| Viewport | Median first render, old → new | Median update, old → new | Median paint per update, old → new |
| --- | --- | --- | --- |
| 1440×900 | 258 → 287 ms | 19.2 → 20.0 ms | 2.18 → 2.24 ms |
| 390×844 | 253 → 235 ms | 13.0 → 14.0 ms | 1.76 → 1.68 ms |

Neither version repainted in the 600 ms idle samples. The desktop
first render varied across runs. These are local software-rendered
measurements with reduced motion. They exclude network startup and
physical display latency.

### Portable choices · December 30, 2026

[Script and replay checks](rust/server/src/native/matches/puzzles/solution/menu/portable_tests.rs)
bind the host, access method, breached central and selected install price.
They reject a different copy, operation or charge after reopening, including
two replacement lists with the same base cost. The old scripts still run.
The reader must be live on every replica before writing new selectors.

The reader passed 138 focused tests. The [native board check](#native-board-check)
compared 29,159 boards, 40,672 replay moves and 14,729 decision panels.
The isolated database run passed 173 checks including save and resume,
transcript, timeline, puzzle and release recovery.

The writer passed 140 focused, 1,418 standard server and 173 isolated
database checks. The [publication fixture](rust/server/src/native/puzzles/tests/published.rs)
selects a free steal from the public controls independently of the stored
solution. A changed selector fails at the steal. The original solution
survives import, a cold reload, undo and restart. The same native board
counts and scripted transitions passed with the writer enabled.

### Movement, access costs and suspended choices · December 30, 2026

- [Grip exits](rust/rules/src/test_support/board/rig_audit/rulings/elevation.rs)
  cover one, two and three cards, including both replies to the optional
  two-credit cost. In 28 synthetic manual and Smart walks with live and
  reopened decisions, an empty grip earned exactly one draw and one power.
  Declining left one card and cost nothing. The signed sweep tried 105
  alternatives at 41 decisions. [Waiver and replenishment](rust/rules/src/test_support/board/rig_rulings/hardware.rs)
  distinguish an empty grip at the checkpoint from an immediate refill.
- [Temporary rezzes](rust/rules/src/test_support/board/agenda_audit/delayed.rs)
  use two servers and a forfeited agenda. Both grouped and individual
  replies return to the other server exactly once. Reopening preserves the
  prefix and the acting seat. A stale copy or mixed server list is rejected.
- [Native pricing](rust/ai/src/runner/fixtures/actions/prices.rs) checks
  conditional pump and break costs, a separate per-use tax, root and pile
  prices and the balance before and after a first-trash reward. A focused
  comparison against the policy from `6e5f0dd0e` used the same rules for
  both policies on eight stock and eight constructed deals. The baseline
  and each single-seat substitution finished with seven Corp and nine
  Runner wins. The Runner changed two winners, one in each direction.
  All 48 games finished within the limit. Reversing 9,837 menus changed no
  decisions. This panel checks behavior and gives no reliable strength estimate.

The [transition check](rust/server/src/native/matches/timeline/transitions.rs)
tried 11,575 alternatives at 1,739 decisions in 206 games. All 3,488 seat
views matched after restore. The extended recovery search covered 6,852
replies and 1,405 stale inputs from 60 roots. Paid timing checked 50 scripts
and 566 decisions. The catalog sweep reached a move for 1,690 of 2,709
prints across 24,968 seat views. It cannot establish every card interaction.

### Active card text and departing cards · December 30, 2026

- [Effective abilities](rust/rules/src/abilities/tests.rs) distinguish
  printed memory and subroutines from counter modifiers, subtype grants
  and trash restrictions. At zero credits, the Corp can replace a blanked
  Architect. Returning its text invalidates that plan without a click.
  A tagged Runner can lose a blanked Jarogniew Mercs for two credits
  while the other resource stays installed.
- [Beta Build](rust/rules/src/test_support/board/rig_rulings/vantage.rs)
  returns the original copy to the stack before Nanuq removes itself.
  A second move before resolution ends that opportunity. Reopening a
  simultaneous order preserves both choices and both outcomes. With
  [Skorpios](rust/rules/src/state/heap/tests.rs), either seat sees an
  empty heap until the Corp chooses whether to replace the destination.
- [Action refinements](rust/rules/src/turns/decision.rs) reject an
  unrelated action and a stale installation handle. Reviewing a copy
  leaves Keep available. [Target operations](rust/cards/src/selection/purpose.rs)
  distinguish what the instruction does from its optional button label.
  Smart timing checks the declared trash decision.
- [Head recovery](rust/server/src/native/matches/timeline/storage/payment_tests.rs)
  checks missing evidence separately from a retired payment. Only the
  authorized Runner can concede a verified, unfinished Heist head.
  Historical frames never grant that permission.

The [native board check](#native-board-check) covered 29,159 boards,
40,672 replay moves and 14,729 decision panels. The two Runner selections
require a named derez on rezzed ice and only a position for the hidden
return. Both seats see the original trash and the separate removal from
the heap. The isolated database run passed 173 cases including cold
watches, saved replies, timeline recovery and replay.

The [transition check](rust/server/src/native/matches/timeline/transitions.rs)
compared 11,575 actions at 1,739 decisions in 206 games. Reopening matched
3,488 seat views. The paid timing comparison exercised 50 scripts and
566 decisions. The extended recovery search tried 6,852 replies and
1,405 stale inputs from 60 roots. The [catalog sweep](rust/rules/sweep.mjs)
checked 2,709 prints, reaching a move for 1,690 across 24,968 seat views.

The [paired Hard comparison](AI.md#checking-a-refactor) used the policy at
`df1525f8b` with a syntax adapter and the same new rules for both policies.
Seed `board-target` paired `spar-hb` and `adv-jinteki` with `spar-shaper`,
`adv-anarch` and `worlds26-16-runner`. Across 18 games, each arm had
1,314 decisions, 1,156 order probes, two Corp wins and four Runner wins.
Choices, memory and traces matched. The six fixed deals test consistency.

### Decisions and Archives orders · December 30, 2026

- [Suspended instructions](rust/RESOLUTION.md) have one owner across
  active and parked groups. Recovery rejects a duplicated occurrence.
  When a cost loses one observer, the other seat keeps its reactions
  and both debits stand. Manual and Smart play discard an expired
  reaction on return even when no order was submitted.
- [Live decisions](rust/DECISIONS.md#the-position-that-issued-a-choice)
  replace their offers when priority splits without advancing the
  revision. Changing timing on a replay still leaves it read-only.
  The [Heist recovery test](rust/server/src/native/matches/heist/tests/recovery.rs)
  checks that only the owner can close a verified retired head, once.
  A damaged frame, an ordinary move and a second concession all fail.
  Catalog tests check printed purposes and the distinction between
  copying, firing and keeping a subroutine.
- [Archives orders](rust/server/src/native/matches/plan/archives/tests/quick.rs)
  check first and later steals, public and unrezzed reactions, a replaced
  installation, one or three available uses and an oversubscribed order.
  An older quote can authorize only one use per tool.
- Synthetic Archives interactions passed both hand settings in 45
  Chromium and 35 WebKit profiles, including short landscape phones
  and all ten iPhone Duo layouts. The 1,440 command checks covered
  order, pause, replacement and renewed quotes. WebKit used software
  rendering after a graphics driver stall. Offline checks covered
  puzzle capacity and replay import.

The [signed scripts](rust/rules/check.mjs) matched 3,488 seat views
across 206 games. At 1,739 decision points, 11,575 ordinary alternatives
agreed with signed, reopened and unrecorded play. The timing comparison
also checked reversed offers and consumed search branches against live
play under each policy. The [extended recovery search](rust/live/tests/recovery/branches.rs)
covered 6,852 replies and 1,405 stale inputs from 60 roots. The 165
PostgreSQL transcript, timeline and puzzle checks used private schemas.

The [paired comparison](AI.md#checking-a-refactor) used the policy from
`f94804364` with an adapter for its text inputs. Two rounds of `spar-hb`
and `adv-jinteki` against `spar-shaper` and `adv-anarch` with seed
`retirement` gave eight deals per arm. Choices and memory matched,
including 1,628 menu probes per arm. Both policies saw the updated rules.

### Pending abilities and access timing · December 30, 2026

The [ownership inventory](rust/RESOLUTION.md#ownership-inventory)
links each kind of wait to expected legal choices, charges and returns.
The audit grouped 682 variants from 62 runtime and control enums. Those
counts measure what was reviewed. A catalog walk cannot by itself tell
whether all drivers agreed on the wrong result.

- Temporary blanking retires only the affected trace reducers. Already
  paid reductions stand. A parked caller keeps its own persistent upgrades.
  Reinstallation gives neither an old free rez nor an ice strength bonus.
- Takobi spends two of three power before showing the breaker choice.
  Baklan's selected spend survives trash replacement. A paid edge break
  reads the current position in the same encounter. Tests inject changes
  at these waits to distinguish target timing from a second activation.
- In the extra-breach checks, two steals lead to one two-tag consequence.
  An access fee declined before seeing the card does not spend the
  attack's actual access allowance.
- Recovering By Any Means with Déjà Vu leaves the turn effect in force.
  Film Critic can end the access before a pending ability triggers.
  Once By Any Means starts, both the trash and the damage resolve.
  The [priority pair](rust/rules/src/runner/tests.rs) checks two net
  damage before hosting on the Corp turn and zero when hosting first
  on the Runner turn. Both branches return to the same parent once.

The full rules suite passed 6,177 tests. The native server passed 1,352
standard tests and 136 selected checks against disposable PostgreSQL.
The extended recovery search covered 6,852 replies and 1,405 stale
choices. The scripted driver matched 206 games and 3,488 seat views
through restore. The first attempt used different puzzle and binding
seeds in two new branches. Giving each branch a matching ID and seed
restored identical handles. Paid timing passed 50 scripts covering
566 decisions and 39 outcomes.

In an isolated compatibility check, the candidate saved an order for
a free steal or hosting, then a second decision after selecting the host.
Reader `21a73270c` resumed and replayed both positions. The encoded
offers and both seat views matched. The reader saved the second decision
again and the candidate completed both answers from that save. Build
444 rejected both new pauses for resume and playback, as intended.

The unfiltered history walk checked 2,709 prints, 24,968 seat views
and 24,893 seat events. Four disjoint print lists covered 109,152
action transitions across 12,369 positions with choices. The 92
paired AI results were byte-identical to the preceding deal set.
The AI library passed 2,429 tests. Clippy reported the same 37
diagnostics as the previous comparison after normalizing line numbers.

The synthetic native-board checks exercised Film Critic ordering,
Takobi targeting, Flagship's access hint and the second extra-breach
steal in 45 Chromium and 35 WebKit profiles. They checked reachability
and the submitted key on short landscape phones, all iPhone Duo sizes,
tablets and desktops, with fold, safe-area and mixed-input variants.
These were headless browser profiles. Physical devices were not used.

### Suspended access reader · December 30, 2026

The [order recovery check](rust/rules/src/runner/reactions.rs) starts
with a free steal and an optional host on the same agenda. Reopen the
order, choose the host and reopen the yes/no decision. Accepting hosts
the agenda. Declining steals it with zero credits. The required reader
bit stays set below the decision and clears in both branches. This
release reads the grant and leaves creation of new orders to the next
release. The focused rules check passed 678 cases.

The full gate stopped build 445 before deployment. An older Film Critic
scenario let the driver choose the order and expected seven credits even
when hosting ended the access first. It now explicitly selects the payout
first and keeps all its scoring, counters and credit assertions. The
companion scenario in the access writer exercises both orders.

### Translated board updates · December 31, 2026

A browser can wrap text in another element between renders. React can
then fail to insert a label before that text or remove it from its old
parent. Keep a changing phrase inside one element. When a caption switches
between different arrangements of icons and words, replace the caption
and keep the control, focus and board in place.

The [translated board walk](tests/audit/translatedBoard.mjs) wraps the
Archives count before scoring, then the pile cue before choosing a card.
Check the destination, install and spend a click to change the Purge cost
label. Each activation must send one matching action and leave the original
table mounted.

The same walk wraps the Runner's event price before returning to a basic
run. Check that the original Run button stays mounted, the short-board
caption returns and only the next tap sends the run. As Corp, switch from
replacing a host to installing an upgrade. Only the caption should change.
Both the server title and its shortcut use the same destination label.
Replace that label when its verb, cost or icon layout changes, even when
the destination stays the same.

The [Rewind walk](tests/audit/rewindMessages.mjs) changes the
selection after wrapping the status. The [recovery walk](tests/audit/boardRecovery.mjs)
also covers a pending move during a repair.

These walks, a failed log read followed by Retry, solo Rewind and the
localized release preview passed on 45 Chromium and 35 WebKit profiles,
including short landscape phones and every iPhone Duo layout. A separate
walk replaced a card title with a draw message. The board advanced on
all 80 profiles and 59 displayed the compact caption. These checks emulate
text wrapping and screen layouts. They do not exercise a specific translation
tool or physical phone.

### Pending abilities and queued actions · December 30, 2026

With two installs from License Acquisition, replacing Team Sponsorship
and reinstalling it could offer a third install. The
[rules case](rust/rules/src/test_support/board/installation/conditions.rs)
checks the extra offer, the option to decline and the resulting board.
The [signed scripts](rust/rules/check.mjs) leave the source in play, remove
it or bring the same card back. In both manual and Smart timing, only
the first allows another install. The Runner sees no private options.

The [transition check](rust/server/src/native/matches/timeline/transitions.rs)
now changes policy after signing, compares both menus across reopening
and checks when consent has expired. The 192 extended scripts compared
3,210 seat views and tried 11,239 manual and 11,240 Smart alternatives.
The [three-decision search](rust/live/tests/recovery/branches.rs) checked
6,852 replies and 1,405 stale inputs. Separate cases changed the host,
funding or review policy while an action was waiting.

The catalog walk visited 2,709 prints, with a move for 1,690 of them.
Across 12,369 sampled decisions it exercised 109,152 alternatives in
each timing mode and compared 24,968 seat views. These samples cannot
cover every combination of cards.

The [puzzle socket check](rust/checkPuzzles.mjs) used to compare a
private author command with the public replay. Match Point reports a
decline without its replacement selector. Branch Office reports the
ordered ability. Both demonstrations matched exactly one projected
line and both solutions played through fresh signed menus. All 54
published puzzles passed, along with 136 database-backed checks covering
recording, reconnects, shortcuts and private settings.

For steal decisions, compare the current access, another copy, another
breach and a new run. Direct cases check title protection and whether
damage can be paid. Comparing each policy seat with `18cb49901` on the
same rules gave identical decision traces over 92 paired deals in Standard,
Startup, Eternal and Reboot. None of the 276 games hit a cap or fault.
These deals did not exercise a changed policy choice.

### Rewind while play continues · December 30, 2026

Leaving Rewind open used to start a full history read on every revision. In a
two-seat game with 15 successive updates about 700 ms apart, Chromium and
WebKit each sent 16 requests. Applying the production account limit to those
timestamps would reject five reads even with no other traffic. The same
walkthrough now sends six requests and shows all 17 decisions.

Keep one reader per open dialog, seat, branch and proposal. The first
request starts immediately. Automatic reads wait for the previous reply
and at least 2.5 seconds between starts, leaving capacity for other actions.
A new revision still clears the selection immediately. Only the latest
revision can display the list or enable a rewind.

When a refresh or proposal replaces a focused control, restore lost focus
to the dialog. In desktop WebKit, hover the timing help after requesting a
rewind and press Escape. Only the help should close. The proposal must
remain open and unanswered.

The [private draw check](tests/audit/rewindMessages.mjs) holds a reply
across two more moves. Check the request count and spacing, the cleared
selection, each seat's description and the accepted rewind. The
[proposal check](tests/audit/resumeOffers.mjs) also exercises decisions
while the supporting history is late or unavailable. Both walkthroughs
and the localized release preview passed all 80 emulated layouts, including
short landscape phones and every iPhone Duo layout. No physical devices
were tested. In both desktop browsers a second Escape dismissed the dialog
and each seat could reopen the same unanswered proposal.

Solo games in both browsers covered both hand preferences, 6–13 updates
across a turn change, resizing with a selection and a successful rewind.
Each used two history reads. A selection survived resizing and cleared
when play advanced.

### Browser translation during Skirmish setup · December 30, 2026

On build 440, wrapping a deck identity, a filter count or an opponent skill
description in another element reproduced the same five React frames when
the text disappeared. The trace alone cannot distinguish these cases.
Clearing filters could close the deck picker. A second change during
recovery could leave the retry button on screen.

Keep optional labels in their own elements and update a changing description
as one string. The [Skirmish check](tests/audit/skirmishRecovery.mjs) now
wraps text before switching formats, toggling deck details, changing skill
and clearing filters. It uses a simulated Neural option and deals once
against Medium. The original setup stays mounted throughout.

That check and a separate label and filter walkthrough in both Skirmish
and Deck workshop each passed all 80 emulated profiles, including short
landscape phones and every iPhone Duo layout. These checks simulate edits
to text nodes. They do not identify a specific translation tool.

### Program memory in Deck workshop · December 30, 2026

All 80 emulated Chromium and WebKit profiles above passed with local
drafts, simulated guest or account sessions and the built browser files.
The deck, catalog list and gallery showed the same MU per copy as the
inspector. Checks covered zero MU, different printings with different
costs, a format warning, a non-program, quantity changes and the localized
description on the Inspect button. The release note opened and closed
across all 80 profiles. The runs rotated through all 13 languages.

Touch, desktop keyboard and mouse, and switching inputs on both mixed
profiles worked. The inspector stayed open through phone rotation and
cover-to-inner resizing. Another 49 runs checked the left-hand layout,
including square windows, short landscape phones and both fold directions.
These checks used emulation and DOM accessibility attributes. Physical
devices and screen-reader speech were not tested.

### Offers, payments and return to play · December 29, 2026

A signed turn preview can disappear when the player changes timing at
the same revision. The removed preview failed before spending anything.
End Turn still worked after moving to a different slot. A local No could
not turn into a grouped decline. Changing the other seat’s preferences
preserved a Runner’s choice of credit accounts.

The [transition checks](rust/server/src/native/matches/timeline/transitions.rs)
signed reversed menus and compared live, scripted and simulation steps.
The 186 scripts covered 1,558 decisions, 11,083 manual alternatives and
11,084 Smart alternatives. The separate recovery search followed 6,852
replies and checked 1,405 stale inputs. In the library comparison all 27
matchup summaries across 99 games matched the preceding engine check.

The catalog walk tried 109,152 alternatives in each timing mode across
12,369 sampled decisions. After the final consent and recovery changes,
the ordinary walk repeated with the same 24,968 seat views and 24,893
seat events. The final build repeated the extended script branches and
the specific cases above. The catalog walk samples synthetic positions
and cannot cover every combination of cards.

Old checkpoints included a pending event at concession and a steal
awaiting a two-card shuffle. The first opened to the same finished board
for each seat. In the second, the Runner shuffled both cards into the
stack before the first uninstall reaction. The browser checked 29,063
native boards, 40,576 replay moves and 14,681 decision panels.

### Opponent skill and phone footers · December 29, 2026

With a simulated 34px bottom inset, the Skirmish footer used to paint 23px past the sheet. The [shared footer styles](ui/frame.css) now keep the cover inside the border and prevent raid text from showing below the Heist controls during scrolling. At 402×874 with the iOS radio radius simulated, the skill buttons stayed rectangular in Skirmish and campaign briefings. The four-choice row also fit at 320×568 in all 12 translations in Chromium.

Checked the built app in 45 Chromium and 35 WebKit profiles, including short landscapes and all iPhone Duo layouts. Each used English with the right hand and Neural available, then German with the left hand and three skills. Expanded deck details, changed skills, opened both starting cards and the Heist deck, and checked the submitted requests for all three modes. Desktop WebKit drops the focus ring on arrow selection even on plain radio buttons. Rechecked focus and selection after arrows and the visible ring on keyboard entry separately. These runs used emulated displays, fixture accounts and socket replies, without physical iPhones or full matches.

### Compound costs, instructions and decision ownership · December 29, 2026

The [resolution checks](rust/RESOLUTION.md) cover separate spends, a restricted
split, payment observers on both turns, a grouped income order interrupted
by a breach and conflicting saved questions. An isolated timing test
interrupted an existing tag choice with damage. Before the fix the paid
prevention returned to the tag choice with the hit still pending. It now
finishes the hit before restoring the original choice, including across a
manual split and an intervening observer. We have no ordinary play sequence
for creating that particular overlap.

The frozen ice toll fixture used to leave the run to flush a queued
instruction, then switch back to the encounter. It now passes priority inside
the run. The original frozen choices, receipts and outcomes passed unchanged.
Two server builds alternated on signed saves for a pending steal, tag removal
and both orders of a mixed payment. The 15 isolated campaign and delivery
tests passed. The recovery search covered 6,852 replies and 1,405 stale inputs.

| Sample | Parents | Ordinary choices | Children reopened with a pending answer |
| --- | ---: | ---: | ---: |
| Extended scripts | 1,558 | 11,084 | 647 |
| Transaction fixtures | 5,642 | 16,080 | 1,499 |
| Catalog walk | 12,369 | 109,152 | 8,710 |

Samples can overlap. The catalog walk covered 2,709 prints, with moves for
1,690 in the sampled positions. The separate paid timing scripts covered 566
decisions. The browser read 29,061 boards, 40,576 replay moves and 14,679
panels. The 99-game comparison matched all 27 deck summaries.

### Paid actions and nested encounters · December 29, 2026

With the [new writers](rust/RESOLUTION.md) enabled, two independently compiled servers alternated between authenticated saves. They finished tag removal across three damage selections, paid a four-card damage cost and resolved both orders of a Corp reaction to a click and credit payment. Earlier saves kept their already-paid components. The 482 transaction fixtures compared 16,078 ordinary branches, with a separate check of both seats and the public view during damage in Manual and Smart. Interrupted rez kept the card hidden until reveal. A shield spent its last counter, left play and prevented the hit in that order. Two private HQ losses triggered one response.

The extended and catalog checks repeated on the writer build. The two browser readers agreed on all 40,576 moves from the current export. The native check also covered 29,061 boards and 14,679 panels from 567 tests. All 15 isolated database tests passed. The recovery search and the 99-game deck comparison matched the reader results below.

### Resolution stack and access decisions · December 29, 2026

The [resolution inventory](rust/RESOLUTION.md) lists commitments, return paths and tests. The first release installs readers before opening the new payment and encounter frames. Rules unit tests exercised the new writers. The transaction and browser checks used the compatible server writers.

The extended scripts compared 11,084 choices across 186 games. The 481 transaction cases compared 16,019 choices, including 31 reviewed payments, 13 splits and 30 grouped replies. The catalog walk compared 109,152 choices at 12,369 decision points. It covered 2,709 prints, 1,690 with a move, 24,968 seat views and 24,893 events. Each ordinary branch also ran as a signed choice on a restored parent and without recording. These samples can overlap and do not cover every interaction. The separate recovery search checked 6,852 replies and 1,405 stale inputs. All 15 isolated Heist and cold delivery checks passed.

Independent assertions covered balances at the first reaction, alternate orders, retiring an access after a move, the original caller on a repeated encounter, surviving targets, exact charges, refusals, hidden costs and retained receipts. The paid timing scripts checked 566 decisions. The 99-game deck comparison against build 427 matched all 27 matchup summaries, including 1,140 runs. The ruling audit kept all 914 assertions on 1,399 rows.

The native browser check covered 29,009 boards, 40,476 moves and 14,653 panels. Both replay readers agreed on every move in this export and 40,384 from build 427. The access panel, Stealth response and replay actions passed in 45 Chromium and 35 WebKit profiles, including short landscape phones and all iPhone Duo layouts. These checks used captured synthetic positions with English and German controls and emulated input. They did not cover physical devices, screen readers or a full game per profile.

### Startup sparring · December 29, 2026

All seven decks passed construction checks and use different identities from the Faction and Advanced lists. Selection tests covered both seats, saved copies, pinned lists and older Startup pools. We checked all twelve translations, including card references in the guides. The running local server served the seven exact decklists and the expected versioned scripts, style and translated release notes.

The [Startup walkthrough](tests/audit/startupSparring.mjs) passed all 45 Chromium and 35 WebKit profiles, including short landscape phones, all ten iPhone Duo layouts, folds, safe areas and mixed input. It exercised the workshop filter and search, card links, both seats, faction and format changes, pinning, guides, starting a Skirmish and choosing a deck in a private room. The first 42 Chromium profiles used earlier card counts. Three Chromium and 27 WebKit profiles passed on the final source bundle with longer timeouts. Eight WebKit profiles used the packaged app and software rendering after a WSL graphics stall. The packaged app also passed the mixed mouse-primary Chromium walkthrough and checks in all twelve translations at 390×844. These were emulated interactions without physical devices, screen readers, native-language review or full matches on each screen.

The [matchup study](SPARRING.md#startup-matchup-check--december-29-2026) covers every pairing. All 7,824 evaluation games finished, including 576 with Neural and Hard swapping sides. Separate scripted checks reproduced Ryō’s successful HQ run after Stick and Poke and LEO’s recovery of the same bioroid with Retirement Plan. Those examples verify legal plays that both pilots skipped in self-play.

### Run effects and replay choices · December 29, 2026

The mounted controls submitted the expected keys for all 21 live choices. The replay checks sought to 19 recorded moves, including both Grappling Hook copies, three Street Magic orderings, paid trash and steal, free and paid extra accesses, and zero and positive deposits. The previous reader retained their shared operands. All 45 Chromium and 35 WebKit profiles passed, including short landscape phones, all ten iPhone Duo layouts, a fold resize and mixed input. Each used English with the right hand and German with the left. These checks used touch, keyboard and pointer input on emulated devices, without physical hardware, screen readers or a full match on every layout.

Across Manual and Smart, continuously and with a reopen at each decision, 28 signed walks checked source loss, nested runs, reinstalling the same copy and installing during a breach. Another 32 checked grip after different firing orders, exact credit balances and total accesses. The [native board check](#native-board-check) decoded 28,869 boards and 40,384 moves, rendered 14,589 panels and checked 980 gameplay keys across 563 contributing tests. An isolated socket test checked delivery and a cold watch for both seats.

The extended scripts matched 3,126 seat views through restore across 186 games. The only board field these scripts did not populate was Heist. All 14 separate Heist campaign, disclosure and recovery database tests passed. The catalog sweep checked 2,709 prints, 24,968 seat views and 24,893 events and their references. It produced at least one move for 1,690 prints. These are sampled positions. A card with no move in its sampled position still needs dedicated play tests.

### Extra accesses, deposits and private draws · December 28, 2026

All 45 Chromium and 35 WebKit profiles passed with mounted decision and replay components. These included the short landscape phones, all ten iPhone Duo windows, a fold resize and the display and safe-area overrides. Both hands used real native seat snapshots, with English on the right and German on the left. Touch, keyboard and pointer checks selected every offered power, virus, free access and deposit option, plus each of three private draw triggers. They checked the submitted key, visible control width, replay captions and seeking on all twelve recorded replies. The previous reader retained the operands. These were emulated layouts without physical devices, screen readers or a full match on each viewport.

The [native board check](#native-board-check) decoded 28,867 boards and 40,318 moves, rendered 14,587 panels and checked 982 gameplay keys from 562 tests. The isolated socket database check included delivery and a cold reopen for both seats. Sixteen separate server walks compared ordinary runs, bypass and two possible forced encounters in Manual and Smart, continuously and reopening at each decision. Each group produced 3, 2, 2 and 3 HQ accesses. The private draw checks also covered an edited deck, duplicate prints, a missing draw and an ordered group.

### Copied instructions and replay choices · December 28, 2026

Checked 45 Chromium and 35 WebKit profiles, including short landscape phones, all iPhone Duo layouts and both mixed input settings. Each used English with the right hand and German with the left. Picked either program for a copied return, both payments for a rez and both the trash and reveal choices. Submitted a single trigger and an ordered pair from the same card. Checked the labels, submitted keys, text fit and seeking for both payments, individual triggers and both orders. Used touch, mouse and keyboard and resized from the cover to the inner display and back with the move list open.

The walkthrough mounted the controls and move list with native views, captured submissions and fixed views around replay moves. It used emulation, without physical devices, screen readers or a complete match on every layout. The previous reader retained card references on all six new replay samples. The [native board check](#native-board-check) decoded 28,858 boards and 40,254 moves, rendered 14,578 panels and checked 980 gameplay keys from 560 Rust tests.

Separately, 24 ordinary command walks compared natural and copied instructions. Twelve more checked earlier delayed-firing cases. Both sets used Manual and Smart, continuously and with a restore at each choice. Isolated tests covered changed targets, derezzed donors, declined effects, grant duration and private choices. The memory check compared 1,728 proposed rigs across both seats with an independent assignment of programs to slots.

### Replacement and counter boost replays · December 28, 2026

The replay move list passed 45 Chromium and 35 WebKit profiles, including short landscape phones, all iPhone Duo layouts and both mixed input settings. The right hand used English and the left hand used German. Checked both replacements of two identical pieces of ice. The Corp saw the old position and price. The Runner saw a private decision. Checked the strength gain on a recorded counter boost, horizontal fit and seeking by touch, mouse and keyboard. Resized from the cover to the inner display and back with the list open.

The walkthrough used native replacement views and moves for each seat. The counter boost used a native move on a fixed Runner view. It covered the component in emulation, without physical devices, screen readers or a complete game on every layout. The [native board check](#native-board-check) decoded 28,855 boards and 40,218 replay moves, rendered 14,575 panels and checked 967 gameplay keys from 557 board scenarios.

### Break row identity and prices · December 28, 2026

Checked the card badge and the encounter panel on 45 Chromium and 35 WebKit profiles, including short landscape phones, all iPhone Duo layouts and mixed input. Each profile used English with the right hand and German with the left. Verified the spoken labels, price components, horizontal fit, submitted keys and selected row for full and partial power-counter breaks. Cancelled and submitted the grip payment with a fee and virus counters. Resized the folded view with that picker open.

A separate motion fixture grouped two hits, inserted a row and verified that the two original rows lit up. Sought through complete, interrupted, shifted and changed-target replay frames. Fixed the test fixture’s overlay at 320 × 568, motion container and synthetic handle length, then repeated the full set. These checks mounted components with native seat views and synthetic replay data. They did not run a full match on every layout or use physical devices or screen readers.

The [native board check](#native-board-check) decoded 28,855 boards, rendered 14,575 panels and verified 974 gameplay keys from 557 Rust tests. Six additional checks with isolated PostgreSQL covered both seats, restoring signed answers and selective breaks, private grip payments, mid-payment draws and manual funding.

### Mixed break costs and interrupted replays · December 28, 2026

Exercised the decision panel and replay controls on 45 Chromium and 35 WebKit profiles, including short landscape phones, every iPhone Duo layout and mixed input. The right hand used English and the left hand used German. Repeated the walk after making the replay check wait for the selected language to load.

Checked Revolver’s total and breakdown for all rows and one selected row, the submitted keys and row choice, and cancelling and committing Audrey’s grip payment with a fee and virus counters. Checked partial and complete replay captions, seeking and horizontal fit. The component walkthrough used native seat views, captured submissions and synthetic replay frames. It did not use physical devices, screen readers or a full match on each layout.

Separate native tests covered signed execution, payment interruptions and cold reopening. The [native board check](#native-board-check) decoded 28,537 boards, rendered 14,411 panels and verified 970 gameplay keys from 550 Rust tests.

### Hosted breakers, blocked Currents and replay payments · December 28, 2026

The component walkthrough passed 45 Chromium and 35 WebKit profiles, including short landscape phones, all iPhone Duo layouts and mixed inputs. Three desktop WebKit profiles needed a repeat after allowing the panel to settle before inspecting the explanation. Repeated all 12 desktop profiles with that timing.

Both action hands used Audrey v2 on Progenitor to boost alone, cancel and reopen the grip picker, and break both rows with the boost. The walkthrough checked the signed request and selected cards, a private explanation for a blocked Current, and seeking to the replay step that showed Hivemind and the completed Hantu break. The inputs used native seat views and a synthetic split replay. Commands were captured locally. Separate native tests exercised submission and reopening. A second walkthrough imported the actual three Runner views from the native driver for both Hantu and Hivemind payments. Both produced a receipt only after the choice. Neither disclosed the request links to the Corp. Only English was exercised in browsers. No physical devices or screen readers were tested.

The [native board check](#native-board-check) decoded 28,855 boards, rendered 14,575 panels and verified 974 gameplay keys from 557 Rust tests. Both readers resumed the same authenticated Hantu payment in a separate two-way compatibility check using a pre-change build.

### Copied abilities, counters and puzzle recordings · December 28, 2026

Exercised the decision panel and run reminder with synthetic Rust views on 45 Chromium and 35 WebKit profiles. Both hands passed, including short landscape phones, all ten iPhone Duo layouts, folds, safe areas and mixed pointers. Opened the run source for both seats and checked the shared access bonus. Spent a virus counter from each eligible holder in separate combined breaks and verified the submitted keys. Checked the purge count, a disabled play and its seven-credit explanation, the affordable play and the copied two-click ability.

Exercised the puzzle recorder with simulated replies. Repeating an opening kept the rest of the solution, a replacement could be undone, and a historical implicit install occupied the right step. A server that omitted the requested cursor left the draft unchanged. Separate socket tests exercised the real editor. The layout checks used emulated browsers and individual components in English. They did not cover physical devices, screen readers or a full match per layout.

### Repeated protection and reaction prompts · December 28, 2026

Exercised the React table on all 45 Chromium and 35 WebKit profiles with the right hand in English and the left hand in German. Included short landscape phones, all ten iPhone Duo layouts, safe areas, folds and mixed pointers. Checked the copy count and accessible labels in the compact offer and picker, opened the inspector and log, and resized with the picker open. Verified the submitted keys for Protect, individual and group skips, a different protector, hosted copies, Manual timing, multiple targets, a grouped search and both seats’ repeated reactions. Checked encounter-specific skips separately.

All 160 profile and hand combinations passed, covering 3,040 commands. Another 84 commands covered encounters and held prompts, including Protect, Skip one and Skip all this time together at 568×320 and 594×368. Retried interrupted Chromium cases and two locator timeouts with locally cached artwork. These checks used emulated input and synthetic decisions. They did not cover physical devices, screen readers or a full room per profile.

Separately passed the Runner’s opening paid ability window and used the Corp’s trash action on Daily Casts with two Fall Guys installed. Switched timing during the signed decision, reopened it and checked the rendered controls in both modes. Manual kept the numbered source and Skip one. Smart showed Fall Guy ×2, Protect and Skip all this time. Verified the saved group decline from both seats and the resulting trash.

### Protection choices and encounter costs · December 28, 2026

Exercised the React decision panel on 45 Chromium and 35 WebKit profiles, including short landscape phones, all ten iPhone Duo layouts, mixed pointers, folds and safe areas. Selected both Savant abilities on Rainbow and a two-row batch on Orion, checked visible and accessible labels, credit amounts and the exact submitted keys and rows after offer reordering. Chose the hosted and loose Fall Guys, checked the confirmation and tested Protect, Decline and declining the batch. Selected a copied boost on Baba Yaga. Exercised the recording hook with a simulated author response to check that an opponent opening keeps its timing edition and a legacy line stays unpinned.

Checked the first inserted row of two identical Wetwork Refit grants and rendered both a self-trash and a hosted flip in the replay control. Used Rust-projected synthetic positions, combining separate payment and result frames for the receipt check. These were emulated component tests. Physical devices, screen readers and full rooms on each profile were outside the check.

### Conceding a match · December 28, 2026

The [concession walkthrough](tests/audit/concede.mjs) passed on all 45 Chromium and 35 WebKit profiles, including short landscapes, all ten Duo layouts, both mixed inputs, hinges and safe areas. Two players used a disposable Rust game. The Runner searched the Traditional Chinese guide, opened Concede through table settings and received an opponent move while confirming. The prompt stayed open until the opponent undid that move. Cancel left the game playable, and confirming from Match or Menu awarded the Corp the win.

Repeated the 80 profiles as the Corp with the left hand selected and confirmed through Settings. Four WebKit interactions timed out during parallel runs and passed separately at 812×320, 540×720, 720×540 and 768×1024. In a separate Skirmish, the confirmation stayed open across cover, inner screen and desktop resizes. Escape sent no move and keyboard confirmation sent one. Heist settings passed the same 80 profiles, including canceling Abandon before confirming Concede. All checks ran headless with emulated displays. Physical devices were not tested.

### Break payments, live drafts and trash destinations · December 27, 2026

Exercised the React controls on 45 Chromium and 35 WebKit profiles, including short landscapes, every iPhone Duo layout, folds, safe areas and mixed pointers. Reordered the same choices, changed the active decision, reopened replacement and run warnings, and checked prepared actions, responses, grip payments and selected rows. Used taps, clicks, keyboard confirmation and a resize round trip.

Repeated the matrix in German with a Rust-projected copied break and its extra credit charge. Checked both self-trash offers and both choices of which row to leave after payment. A third run with motion enabled checked the Archives flight on an ordinary trash and the R&D shuffle without an Archives flight on a redirected trash. All three runs passed. These were component checks with synthetic positions and emulated input. Physical devices, screen readers and full room sessions on every profile were outside this check.

### Icebreaker choices and trigger order · December 27, 2026

Exercised the React table controls with synthetic offers and a First breach editor projection on all 45 Chromium and 35 WebKit profiles, including short landscapes, all Duo layouts, folds, safe areas and mixed pointers. Compared an immediate, run-long and turn-long boost, a mixed stealth requirement and disabled explanations. Cancelled and confirmed one-card and two-card grip payments, including a combined break. Selected both rows across a reversed menu, tried Break all separately and verified that changing branches cleared the draft.

Repeated an order, tapped numbers to change the sequence, collected the payout subsequence with two separate instructions from one source and exercised the compact Pick one controls. WebKit initially cancelled a tap when the drag style disabled the touched handle. Both engines passed after keeping the number active. The matrix used English with reduced motion, browser touch emulation and mouse. It did not cover physical phones or screen readers.

### Install costs and puzzle payments · December 27, 2026

All 80 [responsive profiles](#responsive-ui-checks) passed in 45 Chromium and 35 WebKit runs, including short landscapes, mixed input and every iPhone Duo layout. The table showed 3, 2, 0 credits as layers were removed and kept a mandatory 1-credit surcharge when position costs were waived. Checked reselection, confirmation, cancellation and deferred prices. Also checked the printing retained after an Archives reveal.

The puzzle editor used an isolated native server. Checked recording and editing an opponent reply, confirming the split after one private preview and keeping both source slots for identical cards, including a zero allocation. Resized from 382 × 580 to 669 × 867 and back with the split open. The checks alternated preferred hands and found no page errors or horizontal overflow. These were English component fixtures with separate translation checks. Full lobby sign-in, physical phones and screen readers were untested.

### Portrait opponent updates · December 27, 2026

Ran the [table harness](tests/audit/browserTable.mjs) on all 45 Chromium and 35 WebKit profiles, including short landscape phones, ordinary Duo windows, both fold directions, safe areas and mixed input. All 160 runs passed with English on the right under reduced motion and German on the left with motion. Two Chromium workers stalled and their remaining cases passed in fresh processes. The 42 compact portrait runs kept a 44px tap area and Respond stayed fixed. The log took over on all 42 handoffs to the player. The other layouts retained the floating bar when the log was hidden. Also checked 40 crowded and two-choice decisions and four cover-to-inner round trips with the dialog open.

Checked tap, Escape, both horizontal swipe directions, cancellation, interruption by a new move, a repeated draw, a hidden install, a net payout and a separate break and refund. Used the six-second timer at 382 × 580 in each engine and advanced the scheduled callback elsewhere. Chromium used touch emulation and WebKit used simulated touch pointer events with browser taps. German labels could shorten at 375 × 667 and the two 669px Duo widths. The result stayed visible. No physical phone or screen reader was tested. All 38 recap, receipt and rejoin tests passed.

In Chromium, checked the net payout and refund at 320 × 568 and 390 × 844 in English and all 12 translations. All 52 amounts fit and the buttons stayed clear of Respond and Prepare. A heading or move label shortened in 18 cases. The match log kept the full text. A short drag and a vertical drag left the update in place. Sending another move during the swipe exit kept the new update visible.

Compared six alternating pairs per condition in headless Chromium at 390 × 844 with the same local assets and the linked payout example from [recapEntries](tests/ui/recapEntries.test.ts). The 370 × 95 overlay became a 219 × 44 button inside the existing panel. Median time to the first usable control including harness setup went from 2,467 to 2,375 ms, with isolated table mount from 91 to 97 ms. Taking a credit, drawing and playing Hedge Fund took 62.5 ms together with reduced motion and five layouts in both versions. With motion, keeping the newest entry in its own stacking context removed three extra layouts, returning to 19. The 99th percentile animation frame interval stayed at 16.8 ms. CPU time across the animation window rose from 161 to 169 ms. An 18-step swipe changed no child nodes or text and sent no board commands. These local timings exclude the server and physical display.

### Optional Skirmish opponent · December 26, 2026

The Skirmish and result walkthroughs each passed all 80 [responsive profiles](#responsive-ui-checks), including short landscapes and every iPhone Duo layout. Each pass covered 45 Chromium and 35 WebKit profiles and sampled all 13 languages. Checked selection, role removal, stale preferences, model availability, reconnects, rematches and replay sharing with fixture accounts and socket replies. Physical phones and screen readers were untested. After the browser files were split, the controls and CSS were unchanged. Rechecked the browser build, practice, home activity and prefetch tests.

With the release library installed, signed-in Chromium sessions on isolated databases played both sides against Neural. A regular account with a stale level 4 preference saw only the original three choices. Submitting the admin deal with forged role and capability fields still failed. The Corp check used a signed test client to end the turn and verified the Runner response in the browser.

### Game updates · December 26, 2026

[The reload walkthrough](tests/audit/updateReload.mjs) passed 45 Chromium and 35 WebKit profiles, including short landscape phones, all ordinary iPhone Duo sizes, both fold orientations, safe areas and mixed inputs. The emulated runs rotated through English and all 12 translations. They checked a notes-only reconnect without a refresh notice, opening What’s new and earlier highlights, fetching only the changed UI script in the background and refreshing from the notice or the dialog after dismissal. The walkthrough uses local account and socket fixtures. No physical devices were tested.

An in-memory build without this release entry produced the same catalog, UI, stylesheet, three optional modules and 63 gameplay packs. Only the 12 release translations changed. See [the timed comparison](COLD_LOAD.md#reload-across-builds) for transfer sizes, time to Keep and board updates.

### Opponent update bar · December 26, 2026

Checked all 45 Chromium and 35 WebKit profiles with both hands, including the ten ordinary Duo sizes, short landscape phones, display overrides and mixed input. All 160 runs passed. Used English with reduced motion and German with motion. Checked earlier actions, expanding the folded row, opening the log, the unread dot, dismissal by swipe, Close and Escape, interrupted gestures and a move arriving during a swipe. Where the inline log was readable, checked suppression before hiding it to exercise the bar. A missing hinge value had collapsed the bar in left-handed WebKit. Both engines now pass 40 additional German decision checks, including a 16-remote board.

Used the real six-second timeout at 382 × 580 in both engines and advanced the scheduled callback on the other profiles. Checked holds, keyboard focus, cancellation, reopening and resizing with a dialog open. Used native Chromium touch input, simulated WebKit touch pointer events, browser taps and mouse drags. No physical devices were tested.

The 37 focused recap, receipt and rejoin tests passed. The log audit covered 230 games and 214,340 seat projections. Checked linked play costs, repeated draws, hidden installs, separate campaign payouts, and a full break followed by a refund.

Compared the prior bar with the history strip in headless Chromium at 390 × 844 using the [table harness](tests/audit/browserTable.mjs), local assets, touch and reduced motion. Used one warm-up pair and 12 alternating pairs of fresh pages on the same four logical CPUs. Median first table mount and layout measured 127.7 ms before and 100.8 ms after. The three updates together (take a credit, draw, play Hedge Fund) measured 78.8 and 62.9 ms through synchronous layout, with five layouts and 23 paint events each. The test bundle grew by 4,647 bytes gzipped. Concurrent builds produced wide variation and the opposite timing direction in unrestricted trials, so these measurements establish no speedup. This check excludes server and network startup.

With motion enabled, an 18-move Chromium touch swipe translated the bar 108 px with no changes to its child nodes or text and no game commands. During the drag the page used 3.48 ms of scripting and 0.75 ms of layout. Release dismissed the bar.

For the sizing pass, recorded a 390 × 844 Chromium touch viewport at 2×. Taking a credit used 50 CSS pixels of height, drawing used 94 and playing Hedge Fund used 95 including the payment and two earlier moves. After six seconds the row folded to 46 pixels with a 44 × 44 close button. Swiping right dismissed it and left the unread dot. At 320 × 568 the animated refund label stayed behind the update. Checked the click explanation, Escape and opening the log from Earlier at 320 × 568, 390 × 844 and 594 × 368. No gesture sent a game command.

Repeated all 160 layout and hand combinations and the 40 German decision checks after fixing caption wrapping and the stacking order. All passed. The English expanded payout at 382 × 580 went from 102 to 94 pixels in Chromium. WebKit had cut off the server name after an inline glossary button. The German ice install now shows the destination on three lines at 320 pixels and two at 390 in both engines. Separately verified that keyboard focus removes the caption height limit at all three click-test sizes.

Long labels in the folded row can still end in an ellipsis. Two Chromium safe-area checks reported a small credit label overflow immediately after forcing the fold. Repeated both in German at 390 × 844 and 667 × 320 with the real timer and loaded fonts. The credit, draw and play labels fit in full. Expanding and closing the bar worked in both cases.

### Access fan and compact returns · December 26, 2026

Used the [responsive profiles](tests/audit/responsive.mjs) with the match header and a three-card R&D access at Quick. Repeated each of 45 Chromium and 35 WebKit profiles with English on the right and a crowded German board on the left. With both hands, all 480 pulls finished (294 corner, 96 low, 90 full fan). All 800 choice centers were clear. The 640 taps and clicks sent the expected commands. Checked 48 resizes and 14 horizontal pans. Of the 390 tucks, 369 met the decision edge and 21 stayed on the mat side of a wider gap. A second hand measurement on the inner Duo had been cutting the second pull short. Both engines now complete it.

Of 160 returns, two were cut short after Steal. At 768 × 1024 with the crowded board, the score tray grew and Auto removed the opponent’s hand. Two scroll events invalidated R&D’s position. Holding the two unclaimed prints until the hand cleared let the final return finish in both engines on a focused Quick rerun. Chrome also finished this sequence at Steady on 768 × 1024, 390 × 844 and 568 × 320.

Checked HQ, theft, trash, skipped turns, held touches, rotation and reduced motion in 24 separate Chromium cases. In WebKit with reduced motion, both hands on the Duo cover, inner screen and short landscape made 18 reveals without travel. Both seats completed the [run sequences](tests/audit/runSequences.mjs) at 390 × 844, 568 × 320 and 1440 × 900. These are emulated screens. Physical devices and assistive technology were not tested.

Compared the old fade and the shared fan in Chrome 149 with GPU compositing and rasterization enabled. Used fresh contexts, local assets, DPR 3 and four trials per version in alternating order. At 390 × 844 and 4× CPU slowdown, median time to an actionable Keep went from 3,223 to 3,247 ms, with all five cards decoded at 3,401 and 3,438 ms respectively. Both made 13 requests. Individual starts varied by nearly two seconds.

At normal CPU speed and Steady, continued into R&D and left all three cards. At 390 × 844, median layout events went from 52.5 to 50.5, layout time from 36.1 to 33.9 ms and paint time from 53.7 to 21.5 ms. At 568 × 320, layout events went from 52 to 47.5, layout time from 23.5 to 24.8 ms and paint time from 39.8 to 21.2 ms. Chrome flagged three fan animations per old trace and none on the new card layers. Scan, flash and run path effects still reported compositing limitations. The 95th percentile frame interval changed by less than 0.2 ms in both layouts.

### Run controls and off-board card art · December 26, 2026

At 1440 × 900, loading a font changed which abilities shared a row. The first funding action then moved the encounter panel up 23.3 px before it settled. Measuring the panel edge after the rows settled removed that shift in three fresh trials. Across the 45 Chromium and 35 WebKit profiles, both hands passed 480 encounters covering funding, weakening and installing a breaker during a run. All 9,022 hittable samples on 3,360 controls still reached the same target. Nine rapid repeats sent no extra commands. Three navigation batches and seven action timeouts passed with less concurrency.

[Run progression](tests/audit/runProgression.mjs) passed all 1,040 layout and language combinations for both seats in Smart and Always pause. The match header exposed an 8 px shift on the 1114 × 720 hinge when Hint disappeared. After reserving the same height for the paired tools, all 130 affected combinations passed on rerun. Compact access hides an unavailable Continue. A repeat in that position must never steal the agenda. The [two-seat sequences](tests/audit/runSequences.mjs) now inspect the installed Self-modifying Code in its ability row, verify dismissal spends nothing and wait for the reveal and repeat guard before deliberate access choices. Both seats completed all nine scenarios in Chromium at 390 × 844, 568 × 320 and 1440 × 900.

When inspecting a text-only card mention at 390 × 844, delaying the original used to leave a blank print. The matching thumbnail filled the same 329 × 460 box, with one request for each size. In a separate hold, Chrome requested the thumbnail at 132 ms and the original at 388 ms. A quick touch, blank back, scroll and simulated data-saving mode started no preloads. Repeated holds reused one request. Checked the original arriving first, a failed thumbnail and changing cards with requests in flight.

On WebKit a portrait hold at 669 × 867 used to narrow from 600 to 566 px when the original decoded. Sizing the row first also fixed translated notes at 382 × 580. Across the 80 profiles, 144 holds, 144 dialogs, 28 hovers and 14 keyboard previews passed, including short landscape phones, Duo cover and inner sizes, both hinge orientations and both hands on wide touch layouts. Each of the 308 cold previews requested one matching thumbnail. None of the 320 upgrades moved the image or its container. Also checked 41 previews with Russian notes and 24 with Russian art. Chromium used emulated touch. WebKit used synthetic holds and Playwright taps. No physical device or screen reader was tested.

Compared with `e9d801700` in Chrome 149, eight alternating samples per version used fresh contexts, local media and no concurrent audits. At 390 × 844, 3× scale and 4× CPU slowdown, median time to a hittable Keep went from 3.71 to 3.45 s and five decoded cards from 3.82 to 3.63 s. All 16 openings made 13 requests and sent one correct command. At 1440 × 900 and normal CPU speed the funding action took a median 15 layouts in both builds, 6.81 → 7.04 ms of layout and 40.17 → 41.01 ms of style work. Times varied substantially. The timings include the tap and 400 ms of settling. The first four samples per version with parallel audits also had equal median layout counts (16).

### Inspect, Back and table dialogs · December 26, 2026

All 45 Chromium and 35 WebKit profiles passed 131 animated and 131 reduced-motion walkthroughs, including short landscape, Duo cover and inner sizes, both hands on wide touch layouts, hinges, safe areas and mixed input. Checked both seats, full cards, the match menu, Escape, the log where offered, a crowded scrolling hand, an early Back, one Gain command and resizing an open dialog. Used the isolated table with English and German, local media and emulated input. The animated sweep passed with fewer parallel WebKit pages after a timeout and crashes. One reduced-motion locale timeout at 382 × 580 passed on retry. No physical device or screen reader was tested.

On a six-card Corp turn, Inspect and Back each jumped 117 px at 390 × 844 and 82 px at 382 × 580 before the glide. The panel now starts at the previous edge in both directions. The toolbar stayed fixed. Compare the first animation frame against the last settled frame, then reverse at 45 ms. Rotating while the slide was held left five rows at their old offsets on a 390 × 844 phone. After the resize fix all 20 Chromium and WebKit rotation checks cleared the translations and temporary crop.

The first isolated comparison omitted the [opening style](openingShell.ts). It triggered a font load on Inspect that the built match did not. We corrected the [fixture](tests/audit/browserTable.mjs) and repeated both sides. A local match with the same synthetic snapshot and the fixture agreed on the computed fonts and the positions of the mat, hand and task before and after Inspect.

Compared `b24acb22e` with `3cc8f0fe1` in offscreen Chrome 149 on Windows at 390 × 844 and 3× scale. Six trials per version covered Inspect, full card, Close, Back, Menu and Close. Median time in Paint fell from 36.4 to 12.1 ms, counting overlapping spans once. Style work fell from 136.7 to 90.6 ms. Layouts went from 23 to 22, but layout time rose from 22.8 to 25.2 ms, mainly on Inspect. No continuous layout during the glide. The 95th percentile gap between active deliveries stayed near 5.5 ms. With hardware compositing and rasterization enabled, separate traces at both phone sizes showed 19 → 0 compositor failures after eliminating touch color transitions.

With four fresh Chrome processes per version at 4× CPU slowdown, median time to hit-testable Keep went from 3.13 to 2.92 s. All eight taps emitted the expected command. These table loads excluded server and network timing. In the traced action-board mounts, median time to a usable Gain rose from 104 to 134 ms and all art and fonts were ready in 231 → 259 ms. Without tracing, ten more trials per version measured 129 → 131 ms for Gain and 257 → 246 ms for all art and fonts.

With the corrected fixture, all 158 cases passed across the same 80 profiles. We rotated through English and all 12 translations. Checked rapid Inspect and Back, full cards, Menu, closing each dialog and a single Gain. Repeated 72 cases left-handed, six with reduced motion and four with a held press during unfolding. At 594 × 368 a horizontal pan brought both ends of the server row into reach together. All WebKit cases passed with two pages after a timeout in the three-page run.

The initial wider audits found a compact access visibility mismatch, a retired inspector selector and a desktop funding shift on both builds. See the follow-up above for the corrected checks and results.

### Rust boards in the browser · December 26, 2026

The native board check decoded 28,597 synthetic views and rendered
14,441 decision panels from 550 Rust tests locally. The server passed
1,311 ordinary tests and 136 PostgreSQL transcript tests. The latter
included a signed choice with both sockets open, followed by a cold
watch on another replica for each seat. The waiting opponent never
received the queued answer.

The check rejected independent mutations to a log cause and a payment
event, a link to the wrong played copy, null and absent queued answers,
and a caption missing a template argument. Running it on other cards
found an invalid subtype event in recordings, malformed bids, discount
and advancement prompts, and actions missing localized verbs. The
observer fixtures also needed the full-access deck projection that
the server applies after filtering the board. The recording reader and
its disclosure checks stayed unchanged.

French prompt checks passed for both seats and both preferred hands in
all 80 emulated profiles (180 Chromium and 140 WebKit cases). These
included the short landscape phones, every Duo size, folds, safe areas,
mixed input, resizing, the full log and the outgoing choice keys. Under
load some runs timed out or tapped a covered card. They passed after
targeting the exposed card and retrying in smaller groups.

The matrix used mock sockets, signed Excavator choices, representative
menus on four other Rust prompts and synthetic single picks for the
remaining verbs. Separate checks used the final bundle with signed Rust
menus for both seats in Chromium at 594×368 and 1366×768 and in WebKit at
768×1024 and 740×760. These checks cover captions and selection. They
do not play through every multi-card effect or exercise physical devices.

### Smart timing and additional rez costs · December 26, 2026

The production browser lost the board when a queued effect arrived without
its caption, both on a live update and on reopening. With the repaired Rust
projection, the original and updated Chromium bundles accepted both
affected saves on live updates and on reopen. Only the queued caption
changed in the compared snapshots. The updated bundle also accepted the
older null caption. The 22 native priority tests checked labels across a
save and reopen, seat privacy and interrupted answers. Eleven browser
message and card menu tests passed.

Chromium and WebKit both reproduced the original crash. After the fix,
all 320 synthetic French cases passed across 45 Chromium and 35 WebKit
profiles, including short landscape phones and every Duo layout. They
covered ordinary and missing captions, interruption, reopening and the
opposing seat. Seven English checks with the answer field omitted also
passed. The first French run had 61 local timeouts and one WebKit crash
before its socket opened. All 62 passed on targeted reruns. The layouts
used emulated devices and mock sockets.

A separate local experiment passed compact Rust test boards through
`decodeLiveFrame` as live updates and watch replies. React rendered the
selected caption before and after restoring the checkpoint. The opponent
and public observer saw no answer. A strict check rejected missing answers
even when the browser could display a fallback for older snapshots.
For Pinhole Threading, both seats decoded the payment. Reintroducing a
play reference on a title-only cause failed the log reader and the
independent payment event check. This experiment ran outside CI.

Ob’s install during a run failed when a mandatory additional rez cost
could not be paid. Replaying the original 680 choices kept the same
selection and resumed the run. Twenty focused rules checks covered
payment, disclosure, waived costs and reopening.

### Revealed grip and blocked runs · December 25, 2026

Reversing the Runner’s private hand preserved the Corp’s board and observation for both full-grip grants. Native spectator and recorded-board checks covered duplicate handles and the original order for owners and full replays. The frozen interrupted-choice test passed all 126 cases.

Two recorded choice sequences reproduced an offered run failing after further runs were prohibited. The repaired [run start](rust/rules/src/run.rs) preserved the choice hashes through decisions 143 and 672. Each could continue without a run. Both reached a result with simulated subsequent moves.

The browser showed the restriction and accepted **Continue without running** once for the mark, a named server and selected ice. All three Rust projections passed with both hand settings in 45 Chromium and 35 WebKit layouts (480 transitions). The same layouts also passed a synthetic revealed-grip walkthrough with inspection, replacement, hiding and restoration. Seven profiles additionally dismissed an inspection when the tag disappeared. After a local resource stall, 17 WebKit profiles passed on retry with the same assets on Linux and a longer input deadline. These checks used simulated sockets and emulated devices.

### Live board recovery · December 25, 2026

The [socket tests](tests/ui/socketTraces.test.ts) cover signed predecessor links across retries, delayed replies, inactive subscriptions, duplicate revisions, visibility and spectator feeds. The built client also passed a routed disconnect in 45 Chromium and 35 WebKit layouts, including short landscape and every iPhone Duo profile. After a simulated abnormal close it waited for the renewed watch before acknowledging the same revision. Stale and unrelated pushes produced no receipt. Returning Home cleared the table.

Both engines also passed controls for a rolling restart, tracing disabled, backgrounding and synthetic page exits and returns. A simulated return from the back/forward cache on an established table rechecked the account without fabricating a recovery. These browser checks used fixtures, simulated lifecycle events and no outstanding commands. They did not exercise a physical device or an actual cache eviction.

### Runner access animations · December 25, 2026

The [access history](tests/ui/accessHistory.test.ts), [public pool](tests/ui/publicPileBatches.test.ts) and [HQ order](tests/ui/hqOrder.test.ts) checks cover private receipts, duplicate copies, partial updates and the difference between taking a card and leaving it. Nine signed native-server sequences included HQ, R&D, installed cards and set-aside effects. Replaying those projections through the board preserved distinct HQ placeholders after rotating with two identical copies visible.

The board walkthroughs passed 880 English right-hand routes with animation and 560 German left-hand routes with reduced motion across 45 Chromium and 35 WebKit profiles. They covered every Duo layout, short landscape phones, keyboard and pointer input, details, the log, rotation and switching to reduced motion. An early press revealed a hidden answer without submitting it. One motion-preference timeout passed on retry. Hinges were emulated in Chromium only. No physical touch devices or screen readers were tested.

In a live two-seat match at 1366 × 768 with chat open, a full Grip originally forced a compact receipt that slipped under the disabled Continue button. Fitting the fan above the hand and removing that disabled dock during multiaccess cleared both problems. The live match and 84 further layout checks passed. On small boards the choices and previous result take priority over a persistent fan.

Against `6b5bf6c9`, two trials per build on the reference server used the same seed, media and Chromium 149. At Steady speed a visible HQ hand revealed the first choice in 688 ms and the next two in 488 and 484 ms. Across three pulls and the score and return, median layout time fell from 52 to 42 ms and paint from 139 to 118 ms. The compact phone timings were similar between builds. The longest desktop frame gap grew from 42 to 108 ms on a busy machine. Gzipped scripts and styles grew by 9,606 bytes (0.65%). The [throttled opening](bench/coldLoad.mjs) at 390 × 844 reached Keep in 9.25 s versus 9.13 s and decoded five prints in 12.31 s versus 11.99 s.

Overlapping the HQ lift and turn brought the Steady reveal to the same 189 ms as R&D, then 132 ms per consecutive pull. Against `6baa4f3a7`, two live trials per build at 1366 × 768 measured 1.67 s versus 0.41 s total with choices concealed across three HQ accesses. Two cards returned and the third scored. The timing change passed animated and reduced-motion checks on all 80 browser profiles above.

Holding an emulated touch through the turn in Chromium could release onto a newly visible choice. The [tap guard](ui/table/useTapGuard.ts) now remembers that the press began before the reveal. On all 80 profiles, an early press over Trash spent nothing and a fresh tap worked. Three Chromium tablets used the duplicate-card scenario to keep the answer hidden until the press began. WebKit touch emulation covered short taps only.

### Translated prompts and rematch replies · December 28, 2026

Browser translation can move even a space between glossary links. In build 412, changing the lesson or language on Home could then make React insert a link relative to a text node that had changed parents. We also reproduced failures when a decision changed language and when an opponent's run ended on a phone. Keep editable prose in text-only elements, including the gaps and punctuation around links. The controls, glossary help and live board should survive these changes without emergency recovery.

Run `./postgres run node --experimental-strip-types --test tests/audit/translatedProse.mjs tests/audit/lessonRecovery.mjs`. The [prose walkthrough](tests/audit/translatedProse.mjs) moves text inside browser-style wrappers before another session starts a lesson, switches languages during the opening hand and follows an opponent into and out of a run. The [lesson walkthrough](tests/audit/lessonRecovery.mjs) also checks the run phase and several updates to the same instruction.

Rematch and replay-sharing decisions can change without advancing the game revision. Repeated presses on **Accept rematch** could submit several requests. A later rejection could cancel the return to the room even when the first one succeeded. Keep one pending decision above the table's recovery boundary until both the receipt and the relevant seat update arrive. If an offer and its withdrawal both went unseen, a fresh read after the receipt can settle the decision without another vote.

Run `./postgres run node --experimental-strip-types --test tests/audit/rematchOffers.mjs`. The [rematch walkthrough](tests/audit/rematchOffers.mjs) delays replies in both orders, repeats an old snapshot, withholds updates, refuses a request and forces a table repair during acceptance. Check the submitted votes, automatic return to the correct seat, manual return from a reopened result and the separate consent to share just one replay view.

All four walkthroughs passed on 45 Chromium and 35 WebKit profiles each, including short landscape phones, all Duo sizes and Chromium's folded, safe-area and mixed-input cases. The tests used synthetic accounts, a local Rust server and isolated PostgreSQL schemas. The prose checks wait for the signed-in welcome and the previous turn to reach the screen before editing the DOM. They simulate text movement and language changes. Actual browser translation products, physical devices and screen readers were not tested.

### Browser edits during multiplayer · December 27, 2026

On build 364, the browser could lose the room after sending **Ready**. A disconnect during the opponent's turn could cause two more failures as the status changed to **Reconnecting** and back. The server restored the board but the player could still see **Try again**. Wrapping text in a local two-seat game reproduced the failures. The Ready label now stays separate from the checkmark. The seat and opponent status lines each update as one piece of text.

Run `./postgres run node --experimental-strip-types --test tests/audit/multiplayerRecovery.mjs`. The [multiplayer walkthrough](tests/audit/multiplayerRecovery.mjs) verifies three deliberate votes, one deal and one reconnect. It holds the new connection while editing the reconnecting label, then checks that the original board shows the opponent's status again without a browser error over either transport.

The multiplayer walkthrough and both setup and lesson checks below passed all 80 emulated profiles against the local Rust server with the shared text wrapper. These checks exercised both pointer types and short landscape phones. They did not emulate an entire translation service.

### Browser edits during setup and lessons · December 27, 2026

On build 363, wrapping the text of **Start match** in an element could leave Skirmish blank while the server dealt the game. A browser tool could also move a space between linked terms on the run phase label or change the parent of a phrase in the lesson instructions. React could then fail to insert a link or remove the old words. Local edits reproduced the production stack locations. The traces cannot identify what changed the original pages.

Keep a plain label in its own element when an adjacent icon appears or disappears. Replace a changing sentence that contains links as a unit. Keep the controls, their requests and the rest of the board mounted. The Skirmish recovery boundary is below the setup state so a repair cannot forget the selected decks or start another deal.

With a local Rust server built, run `./postgres run node --experimental-strip-types --test tests/audit/skirmishRecovery.mjs tests/audit/lessonRecovery.mjs`. The [Skirmish check](tests/audit/skirmishRecovery.mjs) changes sides and wraps the button text, then holds the deal to check the pending state and single request. The [lesson check](tests/audit/lessonRecovery.mjs) moves the text nodes in the run label and in advice that changes as clicks are spent. It verifies the original board stays mounted.

Both checks passed all 80 emulated profiles, including short landscape phones, all Duo layouts and mixed input. Two additional checks passed the same matrix. Rezzing ice as the Corp after wrapping the run text kept the original board mounted. Moving the Skirmish arrow itself triggered a repair that preserved the chosen side and sent only one deal. In Chromium and WebKit, both introductory lessons also finished with edits throughout, including three credit actions before the final run. These checks simulate changes to the page. They do not test a specific extension or physical device.

### Browser edits during a move · December 26, 2026

On build 345, wrapping text in a closed Rewind tooltip before keeping the starting hand left a blank board. The server had accepted the move. A local game with the same lesson and opponent pace reproduced all five stack locations. The trace cannot identify which tool, if any, moved the original text.

The [board walkthrough](tests/audit/boardRecovery.mjs) checks two different outcomes. Switching from rich help to plain text replaces only the help content. The button still points to the same description and the board stays mounted. If an entire decision moves out of reach, [DOM recovery](ui/DomRecovery.tsx) rebuilds the board from the current snapshot. The outstanding command and queued presses belong to the match. A second failure within five seconds offers **Try again**. A repair can dismiss a local selection or dialog.

Run `./postgres run node --experimental-strip-types --test tests/audit/boardRecovery.mjs` with the local Rust server built. The first check holds back the opponent's next board so the 20 ms test delay cannot skip the Undo state. The second uses two seats and delays receipts while updating the board. Only a matching receipt can release a buffered credit press.

The lesson, two-seat recovery and Home walkthroughs each passed all 80 emulated layouts with a local Rust server, including short landscape phones, every Duo size and both mixed inputs. In Chromium and WebKit a separate check wrapped all board text during the lesson. The move completed once on one socket with no error and the saved board reopened. Moving the whole decision panel triggered a reported repair and the board stayed playable. These checks simulated page edits. We did not test physical devices, browser extensions or screen readers.

### Home screen updates · December 25, 2026

On build 318, wrapping the score text before switching the resume button from a solo game to a multiplayer game left a blank page. The first five stack locations matched one production trace. Both traces pointed to React inserting a node. They could not identify what had moved the original node.

The [Home walkthrough](tests/audit/homeRecovery.mjs) wraps or replaces real nodes during lobby updates and changes to favorites. It checks that the score updates, the selected mode and favorite survive rotation, and the account stays connected. Moving a whole section exercises automatic recovery. Another failure within five seconds offers **Try again** in place. Both browsers also recovered automatically from two failures more than five seconds apart in separate desktop checks.

Turning a 568 × 320 WebKit window upright with animated skies sometimes kept the landscape layout. The page extended beyond the viewport even though the portrait media query matched. Using the existing frame for the sky's scale removed a nested size container. Both browsers then switched layouts in both directions on the introduction and all five modes. On the introduction, Campaign and Heist, the calculated width matched the painting in both orientations.

All 45 Chromium and 35 WebKit profiles passed with motion enabled and reduced, including every Duo layout, short landscape phones, safe areas, hinges and mixed input. The first test setup interrupted two WebKit account reads on reload. Installing the socket handler before navigation removed that extra reload. We used isolated guest and signed-in sessions, simulated lobby updates and browser edits, and emulated devices. No physical devices or third-party extensions were tested.

### Subroutines in the opponent’s move · December 24, 2026

The production browser trace resolved to the sweep in [Cascade](ui/table/Cascade.tsx) on build 297. In a paced solo game, the task showed both the opponent’s move and the current decision. Counting all the rendered lights made one fired instruction appear to have two rows. The [board motion check](tests/audit/boardMotion.mjs) reproduced the crash with `CASE=^forced-stop$`. It now checks that only the live copy animates and that two rapid taps on **Next move** request one opponent move and send no player command.

Resizing a WebKit page between cases also revealed an existing ResizeObserver loop. Ten changes between phone, tablet and square layouts raised eight warnings. Deferring [run marker](ui/table/RunTracer.tsx) updates until resize delivery finished brought this to zero while retaining the initial fit before paint. The marker finished within 0.02 CSS pixels of its target.

Both forced encounters, ending the run and resuming it, passed at all 45 Chromium and 35 WebKit profiles in German with `CASE='^forced(-stop)?$'`. They include short landscape, every Duo size, hinges, safe areas and mixed input. Tested both hands with motion and the right hand with reduced motion. No physical devices were tested.

### Playing through updates · December 24, 2026

The [rolling restart walkthrough](tests/audit/rollout.mjs) used real Rust commands, accounts and PostgreSQL receipts with controlled browser message timing. A move chosen before the replacement greeting waited for its board, a move crossing the restart finished on the old socket, and an interrupted receipt replayed exactly once. The lobby kept a draft through rotation and a restart. Both lobby and waiting-room spectator messages waited for authorization and appeared once. A passive profile read recovered from a 503. Public and administrator observers regained their own perspective and saw a move made in the gap.

These interactions passed across 45 Chromium and 35 WebKit emulated layouts, including short landscape, every Duo size, both fold directions, safe areas and mixed input. Both hand settings passed the player and chat cases. On a simulated 390 × 844 phone, automatic scrolling initially left **Watch room** behind the home indicator. Scrolling it to the center before tapping passed all four safe-area cases. The separate board-delivery and session-recovery checks also passed all 80 profiles. No physical devices were tested.

A separate loopback check moved a live browser between two Rust processes on SIGTERM. WebKit reported 1006 and a socket error for a 1012 close even after replying to the restart notice. Chromium and WebKit both received 1001 cleanly after the change. A real input 33 ms and 50 ms after close, respectively, preceded the new greeting. Each browser showed the next revision without an error, with one move and one stored receipt. The [hosted drill](rust/checkHosted.mjs) also tested the HTTP upload and command crossing the restart.

### Access payments and unreadable boards · December 23, 2026

A saved Runner payment during Pinhole Threading had a card title without a copy handle, but the game attached the run event's play reference. The browser rejected the update after the server saved it. The [receipt writer](rust/server/src/native/matches/receipts.rs) checks the disclosed cause separately on the log and event. A public play can still have its own action. An ability or subroutine with a hidden final cause omits the action on both records and their dependent details.

Replaying the decision on an isolated database produced one move and the exact original position. Chromium and WebKit displayed the next step, both after a click and on a fresh watch of the original save. A second tab advanced on a stale refusal. A separate Cataloguer breach reproduced a replay failure for the Corp and spectators. Compacting and expanding that payment now preserves the permitted details for all four perspectives. The 592 selected receipt, transcript and playback tests passed.

The [board delivery walkthrough](tests/audit/boardDelivery.mjs) checks duplicate unreadable pushes, the later valid board, a failed watch and reopening the game. It also checks that the alert fits within one pane. The first pass found the message crossing a side-by-side fold. After the layout change, the alert passed all 80 emulated profiles in Chromium and WebKit, including short landscape phones, every Duo size, display segments, safe areas and mixed input. Tested both hand preferences and resizing an open alert. No physical devices were tested.

### Archived multiplayer results · December 23, 2026

A two-seat regression in the [recording reader](rust/database/src/brief.rs) reproduced pending offers that could no longer be answered. Four Rust projection checks and 35 targeted browser logic tests passed. Completed rematches, side swaps and consent still appear in the result. A pending offer cannot grant replay access.

The client passed 80 emulated layouts (45 Chromium and 35 WebKit), including short landscape phones, safe areas and every Duo layout. Routed fixtures covered the lobby, results, final board, replay and link dialog. Old rooms had no live offers, room settings, chat or active rewind. Current rooms still sent the correct seats and board revisions for rematches, side swaps, acceptance, withdrawal and dismissal. Solo rematches opened the new game. Three extra runs covered both mixed inputs and WebKit at 568×320. Three landscape lobby rows passed after fonts settled and the rows were scrolled into view. The checks allowed the live status dot to extend four pixels and verified each target by hit testing. The fixtures used synthetic sessions and recordings. Physical devices and screen readers were not tested.

### Session recovery · December 23, 2026

A routed browser fixture returned successful account reads and rejected the first 12 WebSocket handshakes. Both browsers immediately attempted a thirteenth connection. The [regression walkthrough](tests/audit/sessionRecovery.mjs) now rejects the first handshake with a session message and close, then the next with a close alone. It checks that a guest token change in another tab leaves Retry available. Retry connected to both the local Bun server and the optimized Rust server with isolated PostgreSQL schemas on all 80 layouts (45 Chromium and 35 WebKit), including short landscape phones and every Duo layout.

A separate fixture exercised the two rejection paths independently on every layout. All 160 pointer and keyboard scenarios passed. A late greeting could not resume a rejected socket. A successful handshake restored automatic recovery for later account changes. Two paused tabs followed a sign-in from a third tab in both engines. All 430 message and button checks passed across English and the 12 translations. Five profiles covered all languages, including both 34-pixel hinges. Two fixture navigations timed out at 1.5 seconds and passed at 15 seconds with the same interaction checks. These checks used emulated devices and synthetic account responses. They did not test physical devices, screen readers or a live sign-in provider.

### Access restrictions · December 23, 2026

Three regression cases reproduced a missing Runner hint for a run-wide lock, protection for copies of one title and a trash restriction without a named source. All 31 focused rules checks passed after the fix. A run-wide restriction takes precedence over an agenda-only restriction. The Corp sees no private hint. An unrestricted upgrade still offers its normal trash price. Two native server checks covered signed resume with a private shortfall and the distinct sources of an off-site access and a trap encounter.

The built client passed 640 checks with synthetic Runner boards across all 80 profiles (45 Chromium and 35 WebKit), including short landscape phones and every Duo layout. Each profile exercised four restriction messages and both preferred hands. All 13 languages were represented. Another 128 checks rotated the screen with the card reader open. On 15 profiles, 60 switches between Catalan and Italian updated the steal and trash hints during the same decision. Opening and closing the reader sent no move. Leave sent the original choice exactly once.

WebKit reported resize observer warnings during some viewport changes, including a control without the hint. The affected interactions passed, and the 1024×768 profile also passed on a fresh page. These checks used emulation. Physical devices and screen readers were not tested.

### Board updates and reconnects · December 23, 2026

On the original client, 32 of 32 presses during a delayed board update sent a second Draw with the old revision. The updated controls sent none. A routed WebSocket harness exercised 128 message sequences, including board and receipt delivery in the same animation frame. A separate test dropped the connection after commit, replayed the same request ID and delayed the fresh board. Reconnecting recovered the original move, discarded queued repeats and let the next manual press use the new key.

Across all 80 emulated layouts (45 Chromium and 35 WebKit), both seats passed 160 Draw and 160 buffered Gain Credit trials. Another 160 reconnect trials alternated seats. All 1,120 receipt checks passed, including rejections, unchanged revisions and advances spanning multiple decisions. These runs included short landscape phones, every Duo layout, hinges, safe areas and mixed input. The harness used synthetic positions.

The [rapid action walkthrough](tests/audit/rapidActions.mjs) passed on all 80 layouts against the built client and local Bun test server. [Counter payouts](tests/audit/counterPayouts.mjs) passed all 1,040 layout and language combinations, including repeated payouts and the last counter on a duplicate. A Chromium launch failed once and WebKit needed its local libraries on the search path. All affected cases passed on rerun. The 20 shortcut and repeat tests, type checks and rendered decision checks passed. Physical devices and screen readers were not tested.

With native metrics enabled, 29 isolated PostgreSQL tests passed for board delivery, stale moves and rewinds, private seats, reconnects, spectator permissions, chat and room activity. The new socket tests failed before the fix. The server now sends the acting seat its board before confirming a fresh move and refreshes a stale watched seat without repeating the action.

The guest registration check exercises both declared and streamed requests over the size limit. In 24 paired trials the server returned HTTP 413 and the expected message for both paths. All five account access tests passed.

### Native Stealth payments and scored hosts · December 23, 2026

Exercised the merged browser bundle with routed reference fixtures across all 80 profiles (45 Chromium and 35 WebKit), including short landscape phones and every Duo layout. Both seats and preferred hands passed 320 scored-host fan and drawer checks. Verified the private sleeve, visible condition, return to HQ and purge, including animation layers, 80 command dispatches and four cover-to-inner-and-back resizes. Also checked 64 tray cases, 64 German cases, 108 reduced-motion cases and 12 crowded desktop layouts.

The Stealth marker was missing in the hover preview and choice reader. After sharing the credit token, all 80 profiles passed across English and the 12 translation packs. Checked the Runner-only payment picker, both seats after settlement, inspecting a source from the log and returning, resizes, motion settings and 40 Chromium long presses. These are emulated interactions. The routed fixtures do not exercise a live socket, physical device or screen reader.

### Private rewind requests · December 23, 2026

[The rewind walkthrough](tests/audit/rewindMessages.mjs) passed on 45 Chromium and 35 WebKit profiles with the native Rust server. The run rotated through English and all 12 translations, including short landscape and iPhone Duo layouts. It checked the structured payloads for both seats, the requesting player's translated draw label, the opponent's visible result and acceptance on a new branch. The layouts and mixed input were emulated. No physical device was tested.

After building the browser and server, run `TRACE7_SERVER=$PWD/rust/target/debug/trace7-server ./postgres run node --experimental-strip-types --test tests/audit/rewindMessages.mjs` from `game/` with the Playwright environment described above.

### Rust live messages · December 22, 2026

[Two signed walkthroughs](tests/audit/liveMessages.mjs) passed on all 45 Chromium and 35 WebKit profiles, including short landscape, the Duo layouts, fold and safe-area overrides, and mixed inputs. Checked English and German decisions, switching hands, reconnecting, rotating with an active decision, keeping a hand, gaining a credit, opening the log, and selecting three cards in the puzzle editor. Both the compact socket messages and the displayed text were checked. These were emulated profiles. Physical devices remain untested.

### Stealth credits and scored hosts · December 22, 2026

Compared to `d0f8d3714` on the same Mac. The focused engine, restore and UI checks covered source attribution, private funding, older menus and pending payments, storing and retrieving a facedown card alongside a public condition, and the right copy of two identical scored agendas. The owner and full-information views retained the hand origin. The Runner and spectator views contained neither that handle nor the printing.

Checked the game board in headless Chromium and WebKit across the 80 responsive profiles above, both seats and both preferred hands. Stealth payments and refills covered 960 cases. All 320 open fans showed the signed changes on the card without a second stamp on the tab. All receipts fit. In six WebKit cases the source scrolled out of view during access and the spend stamp was skipped. Separate checks covered a Stealth run event, mixed recurring sources, reduced motion, keyboard payment and a switch to German during play. Device layouts and touch were emulated. We did not test a physical phone or screen reader.

Scored hosts passed 320 cases covering both the desktop tray and the score drawer. The owner’s move began at a visible hand card or picker. The other seat saw a sleeve appear at the agenda. Political Graffiti left the run portrait when visible and docked at the score area when the portrait was offscreen. Checked 64 German reduced-motion cases, keyboard inspection, folding and unfolding, and 16 quick purges during scroll and after closing Inspect. One WebKit resize warning during a diagnostic did not recur. The crowded desktop tray kept Inspect, the play, points and agenda counters accessible.

For warm updates, we alternated both versions in headless Chromium at 1440×900 and 390×844, both seats, two pairs per interaction after warmup. Median synchronous board update times in milliseconds across the 72 captures were as follows.

| Interaction | Earlier board | Updated board |
| --- | ---: | ---: |
| Split Stealth payment | 8.35 | 7.90 |
| Hosted recurring refill | 6.90 | 6.85 |
| Attach Political Graffiti | 11.10 | 14.90 |
| Purge, closed fan | 7.65 | 11.55 |
| Purge, open score fan | Unavailable | 11.60 |

Layout counts for payment and refill were unchanged. Attachment and purge added work at setup and cleanup. Median cumulative layout time rose from 5.94 to 7.16 ms and 8.06 to 9.53 ms respectively. Eight attachment checks after the final changes to the score row and run origin found seven additional board layouts on desktop and two on the phone. Across all 80 runs the worst per-run 95th percentile animation frame interval was 16.67 ms. No interval reached 50 ms. Transient layers cleared by 1.8 s. The machine was busy throughout, so small timing differences are inconclusive. Frame intervals measure browser callbacks. Display performance is unverified.

The final browser JS and CSS grew by 2,257 bytes gzipped (+0.154%). For [cold starts](bench/coldLoad.mjs), use the same English Standard Corp opening hand, Chromium at 390×844, DPR 3, 4× CPU slowdown, 150 ms latency, 1.6 Mbps down and 750 kbps up with cache disabled. Across five alternating pairs before the last score layout changes, the median within-pair difference to tappable **Keep** was +19 ms. One run took 1.69 s longer, including about a second waiting for the WebSocket. One final-build pair took 9.16 → 9.31 s to tappable **Keep**, 12.10 → 12.22 s to decode all five cards and 12.47 → 12.66 s to accept the choice. All runs completed eight requests to playable. Load varied too much to isolate a small startup delay.

### Saving and delivering moves · December 22, 2026

- Compared with `b1e69c1ff` using the [WebSocket benchmark](bench/moveTiming.mjs) on Bun 1.4.4 with PostgreSQL 14 on a local socket. Six paired launches per deck pair alternated the build order. Each launch ran three games with metrics and traces sent to a local collector. The starter and Worlds games ran for 220 and 420 decisions respectively, with safe undos and replays after decision 100 and a final concession. Timing ends when the acknowledgement and both private boards arrive. Both seats’ views and rewind details matched across builds after normalizing match-specific signatures. The first watch and first move below sample only the first game in each launch. Regular moves exclude the first 20, undos, replays and concessions.
- Immediate undo and finish medians improved in every paired launch. Regular moves improved in 10 of 12. The median first move from a cold server took 0.80 ms longer. These pooled local timings exclude AI selection, internet transit and browser rendering. The setup measures a single table and does not model production contention.

| Operation | Samples per build | Median before (ms) | Median after (ms) | p95 before (ms) | p95 after (ms) |
| --- | ---: | ---: | ---: | ---: | ---: |
| First watch | 12 | 13.62 | 13.61 | 23.25 | 24.14 |
| First move | 12 | 12.30 | 13.10 | 14.43 | 14.21 |
| Regular move | 10,800 | 4.92 | 4.68 | 7.71 | 6.99 |
| Immediate undo | 666 | 14.11 | 5.30 | 20.09 | 8.52 |
| Repeat after undo | 666 | 5.11 | 4.67 | 7.70 | 7.01 |
| Finish | 36 | 16.97 | 5.53 | 23.62 | 9.33 |

- The [recording benchmark](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/bench/engineTiming.mjs) replayed 3,742 positions from 16 deals four times per build. With a fixed header, every run produced the same digest of compressed steps. The median of the four mean encoding times fell from 1.61 to 1.44 ms per position. The median of the four p95s fell from 2.47 to 2.13 ms.
- The lesson test restored the practice step across three warm and cold undos. Extra timeline rows read fell from 47 to zero. The immediate undo tests verified the stored parent, rejected damage and issued new choices on the restored branch. The finish test compared all perspectives to a cold reload and checked a subsequent change in sharing.
- All 270 position, visibility and tracing cases and 75 PostgreSQL/server cases passed. Repeated all 11 tracing tests in Bun. Compared 5,000 generated audience combinations with the previous writer and canonical JSON reference.

### Paid windows after a remote disappears · December 22, 2026

- Reproduced two Hard Runner exceptions. The [movement case](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/ai/runSequence.test.ts) ends the run without success after the last card leaves. The [forced encounter](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/ai/psiAccess.test.ts) leaves ice on a different server and verifies that the Runner passes without spending a click.
- All 103 focused cases and all 1,199 AI and simulator scenarios passed. Compared with `cdb008f4c`, both seats made the same 17,558 decisions with the same winners across 16 manual and 16 automatic games.

### Hard planning and headless play · December 22, 2026

- Timed 40 fresh Hard vs. Hard deals with manual priority on local Bun 1.4.4. Ran `both`, `old`, `old`, `both` with `44 speed-final 540` and the expanded pools, omitting four warm-up deals per process. Throughput rose from 2.19 to 2.89 games/s and from 1,744 to 2,271 decisions/s. Average Runner time per game fell from 293 to 195 ms and projection from 53 to 39 ms. Two move sequences changed and all winners matched. These times include the engine and pilots only.
- Compared against `36806577c` using the [complete-game benchmark](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/bench/hardTiming.mjs) and a fixed Hard opponent across Standard, Open, Unlimited and Reboot. The Runner won 244 of 496 deals in both versions, with two gains and two losses. The Corp won 125 of 240 in both and its choices matched throughout. The schedules included 80 automatic-timing deals per seat. These comparisons informed the search changes and don't establish an increase in win rate.
- All 1,197 AI and simulator scenarios passed. The [run cases](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/ai/runSequence.test.ts) check income, temporary credits and the decision to finish a profitable run. The [paired accesses](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/ai/accessPairs.test.ts) check that a compulsory trash can still justify jacking out. The [breach cases](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/ai/breachGoals.test.ts) check that alternate R&D reveals change the remaining HQ possibilities independently.
- Replayed the earlier projection benchmark. All 3,726 full frames and 7,959 headless decisions and views matched after excluding queued-click previews from the headless comparison. In a separate local simulation the packed observations and results matched over 13,147 decisions.

### Engine projection · December 22, 2026

- Compared with `f924eecec` on local Bun 1.4.4. The [replay benchmark](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/bench/engineTiming.mjs) captures signed decisions on four stock and twelve Unlimited deck pairs. It replays each decision with either all four views or the acting seat alone under headless manual timing. All 16 full games finished. Fifteen headless games reached the 500-decision limit, which counts priority passes.
- Both engines accepted the same 3,726 full and 7,959 headless decisions. The SHA-256 digests of the serialized initial views, move results and views after every decision matched in each mode.
- All 492 focused rule, visibility and recovery tests passed. The match audit passed 2,465 tests covering 20,339 submissions and detected all 2,345 answer substitutions.
- Ran four processes per version in counterbalanced order, discarding the first of four repetitions in each process. The table gives the median of 12 per-run averages in milliseconds, before → after. Setup includes the first view. Decision time includes applying the move and projecting the next board. Timing excludes AI selection, comparison hashes, storage, network and rendering.

| Mode | Setup per game | Projection per decision | Total per decision |
| --- | ---: | ---: | ---: |
| Four views | 0.402 → 0.398 | 0.305 → 0.202 | 0.532 → 0.415 |
| Headless | 0.357 → 0.346 | 0.059 → 0.047 | 0.115 → 0.101 |

### Shared rule state · December 22, 2026

- Ran the [architecture checker](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/audit/sharedState.mjs) against the previous engine and confirmed that it detects the card names and abbreviations removed from shared state. Exercised direct fields, local aliases, string keys, computed prefixes, modifiers and initial run flags.
- The [access cases](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/rulings/legacyEvents.test.ts), [ambush cases](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/matches/resourcesInterrupts.test.ts) and [approach cases](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/engine/approachPass.test.ts) cover stacked bonuses, a choice between imminent effects and spending the final ice rez. The card audit passed 5,322 cases, 4,577 omission checks, 2,465 match tests and 2,345 answer substitutions.
- Restored two pre-change decisions with one or zero ice rezzes left. Both kept the same action keys and accepted the original selection. All 270 prior recovery tests passed without changing their expected outcomes. The [migration cases](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/server/legacyFlags.test.ts) also check repeated saves, spent refunds and changing identities.
- Compared Easy, Medium and Hard with the previous trace policy on 12 Open and 12 Unlimited games. All 7,059 decisions matched. A separate comparison of 288 trace scenarios covered 450 decisions, including reversed bids and multiple income sources. The action keys, recommendations and memory matched throughout.

### Hosted ice · December 22, 2026

- Reproduced the Brân 1.0 crash with a legal Unlimited deal in which Awakening Center hosted Brân on R&D. Of 1,000 synthetic deals with the same two decks, 72 could reach the encounter on the first run with ice left in HQ. All 72 runs ended without an install and all 101 candidate cards stayed in HQ.
- The [inward install cases](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/matches/inwardIce.test.ts) cover hosted Brân, ice firing from Archives, and the difference between firing and copying another piece of ice’s subroutine. The [Caïssa cases](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/engine/spinRunner.test.ts) check movement, promotion and rez costs after a swap onto Awakening Center. All 1,368 tests in the affected files passed with the gameplay audit enabled.
- Restored a pre-fix Brân prompt through the server archive loader. The old install key was rejected and Decline continued play. All 270 printed-rule, frozen-position and prior-outcome tests passed.
- The card audit passed 5,319 cases. All 2,465 match tests passed and their assertions caught all 2,345 answer substitutions, including the three choices when Wormhole fires a subroutine on Brân.

### Verification lookup tracing · December 22, 2026

- Reproduced the timing failure in the game telemetry test by blocking a storage-size query on the same table while delaying the verification request at the rate limiter. The updated test waited for the proof lookup itself. Both PostgreSQL tests passed normally and in two runs with the competing query. The proof span still had to exceed 250 ms.

### Paying for triggered abilities · December 21, 2026

- Reproduced the Algernon payment failure with Adam on two credits and Drug Dealer first. The [turn-start scenarios](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/matches/triggerCosts.test.ts) check the three-credit control, reversed and scheduled orders, a payout, restricted funds and a saved question. A separate Bun check exercised 120 combinations of order, starting credits, timing mode and answer with Rezeki in the same window.
- The [eligibility cases](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/engine/triggerEligibility.test.ts) cover nested costs, prevention and exhausted clicks and counters. The [install cases](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/matches/triggerInstalls.test.ts) cover cards that leave the discard pile, server taxes, hidden draws and losing the source of payment during replacement. All 3,100 tests in the affected files passed with the gameplay audit enabled.
- Restored two pre-fix Algernon decisions through the server archive loader. With one remaining credit, the old Yes key was rejected and No continued play. With two credits, the original choices and keys survived and Yes paid for the click. All 270 printed-rule, frozen-position and prior-outcome tests passed.
- Easy, Medium and Hard each declined the unaffordable saved offer and bought the click in the control. All 31 focused AI tests passed and the 1,567 exported card hints matched the previous build. The card audit passed 5,316 cases and 2,461 match tests, covering all 2,890 reviewed answers.

### Corp decisions after a remote disappears · December 21, 2026

- The [Spin Doctor regression](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/ai/psiAccess.test.ts) reproduced the crash from the seeded game `receipts/nrdb97711/worlds26-02-runner/16` at decision 48. All 32 focused bid and access tests passed on Node and Bun after the fix.
- Replayed all 56 audit deals with Cezve in the Runner list against `6a3c858cd`. The previous AI stopped in six games. The updated AI finished all 56. Actions, reasons and memory matched at all 5,392 Corp and 6,776 Runner decisions both versions completed.
- The two-worker log audit covered 230 games, 53,505 decisions and 214,020 views. All 117 focused resource and feedback tests passed, including recurring refills on the identity and two separate cards for both seats.

### Opening pace choice in AI games · December 21, 2026

- Both walkthroughs passed for Corp and Runner in all 13 languages on 45 Chromium and 35 WebKit profiles. After adjusting the space for paused puzzle receipts, we repeated all 208 square and 52 hinged layout and language combinations. These walkthroughs simulate input on engine-generated boards.
- The [opening tip](tests/audit/opponentTip.mjs) and [opponent play](tests/audit/opponentSteps.mjs) walkthroughs use private board views. Both seats get the opening hand, a puzzle decision, a pending tip claim and a handoff to a real action. The second walkthrough also puts a payment and its payout beside the puzzle controls. Check the spotlight after fonts load, the centered fallback when Menu is offscreen, and both amounts on short and square screens.
- Eighteen live English walkthroughs in desktop Chromium and phone WebKit checked all four AI modes as the first game, guest and signed-in play after a lesson, both legacy Skirmish preferences, choosing or dismissing the tip, account sync and returning to pinned games. A 400 ms profile delay left Keep and Redraw unavailable. The opening hand unlocks after 1.2 seconds if the claim stalls.
- Native input checks in both browsers on 320×568, 568×320 and 1280×720 covered both seats, held keys, backdrop dismissal and a second tap 19 pixels away over Keep. These devices were emulated. No physical device or screen reader was tested.
- The 50 focused UI tests covered profile merges, guest registration, card shortcuts and repeated input. The 38 server tests in `opponentSteps`, `networkSolo`, `heist` and `puzzles` passed along with the concurrent tip claim test in `auth`.

### Solo opponent moves · December 21, 2026

- Both seats passed the [opponent move walkthrough](tests/audit/opponentSteps.mjs) on all 80 Chromium and WebKit profiles in all 13 languages. It uses real private board views and simulated input with controlled timing. It alternates the preferred hand. Costs, payouts, available credits and clicks stayed visible. Next and Auto disappeared on handoff. A second tap at the same point or 20 pixels away, a redirected tap and held Space could not submit a player action.
- The [full run walkthrough](tests/audit/runProgression.mjs) passed for both seats in Smart and Always pause across all 13 languages on 382×580, 669×867, 568×320 and 1440×900 in both browsers. Native keyboard checks covered 320×568, 568×320 and 1280×720 in English.
- Live signed-in games passed 2,080 menu checks across the same 80 profiles and 13 languages. These covered the Runner lesson and Corp Skirmish, translated labels and help, selected pace, hit targets, overflow, Escape and the absence of pace controls during player decisions.
- Live guest games on desktop Chromium and phone WebKit covered both sides, switching modes, inspecting a payout, switching language and refreshing a paused lesson. Older tables kept their settings. The opening lesson prelude played without extra stops. These were emulated browsers without a physical device or screen reader.
- The 22 server tests in `opponentSteps`, `networkSolo` and `moveStorage` covered access, private actions, nested choices, stale timers, repeated requests, rewind and restart. The 75 focused UI tests covered the input guard, card shortcuts, receipts and restoring the log. All 3,762 pauses sampled in 26 games had a public caption.

### Successful runs and Archives rendering · December 21, 2026

Compared `906857036` with the revised board on the same [engine decisions](tests/audit/boardMotionCases.mjs). A local preview in touch Chromium 149 at 390×844 and DPR 2 alternated two fresh contexts per build at each CPU speed. After sharing the steal receipt between picker modes, repeated the three Archives decisions with five pairs at 4× slowdown. The table gives the latest median DevTools event counts in the first second after confirmation. A frame can contain several paint events.

| Decision | CPU slowdown | Layouts before → after | Paint events before → after |
| --- | ---: | ---: | ---: |
| Steal with one card left | 1× | 12 → 7 | 182 → 20 |
| Breach with eight new faces | 1× | 105.5 → 16.5 | 247 → 180.5 |
| Steal with one card left | 4× | 12 → 7 | 155 → 20 |
| Breach with eight new faces | 4× | 104 → 15 | 251 → 183 |
| Host the last card | 4× | 15 → 15 | 72 → 71 |
| Opponent sees a public look | 4× | 12.5 → 12 | 170 → 169 |

At 4×, median paint time for the steal fell from 28.9 to 6.1 ms and layout time for the breach from 36.4 to 30.6 ms. In a 21-card picker, a grouped access, an exact-copy access and a batch exit still took 5, 5 and 9 layouts. Request counts were unchanged. No frame gap exceeded 30 ms at normal speed. The median longest gap at 4× was 118 → 67 ms for the steal, 59 → 60 ms for the breach and 108 → 99 ms for the final Host. A 142 ms Host gap in the initial comparison prompted a check of focus restoration. Skipping it saved no layouts. Keep the original keyboard behavior.

Both browsers also showed 7, 3 and 9 turning portraits at 390×844, 568×320 and 1440×900 for 24 distinct newly revealed cards. Previously all 24 turned. All 24 badges, actions and review entries were available. Accessing the bottom card left 23 choices and the full review. In Chromium, switching from Quick picks to **One at a time** and back kept the same steal receipt. Hosting first and stealing last still produced the normal score-area flight and picker exit.

Two matched pairs at 4× covered both deck look views, readiness after advancement, partial damage prevention, a virus counter transfer and a forced encounter ending the run. Median layout counts changed by at most one per decision. The SVG fallback for ending that run still took about 105 layouts.

The [cold-load check](COLD_LOAD.md) used three alternating pairs on the same saved opening, Chromium 149, English, 390×844 at DPR 3, 4× CPU slowdown, gzip, 150 ms latency and 200 kB/s down. The old page initially displayed an update notice, which requested the font early. Matching the HTML build ID to the server in both samples removed that difference. Median time to a playable control was 8.90 → 8.84 s with overlapping ranges. All five faces decoded by 11.95 → 11.94 s. All six Keep taps succeeded. Compressed JS and CSS grew by 664 bytes in total. Neither build fetched an extra script or JSON pack.

The 75 focused UI and Archives engine checks passed. Run `CASE='archives-(last|large|picks|tools)|peek|stack' node --experimental-strip-types tests/audit/boardMotion.mjs` for the interactions. All 80 emulated German-language Chromium and WebKit profiles passed, including both preferred hands, last-card Host and Remove, and reduced motion. A separate sweep checked the successful-run curve, timing, cleanup and reduced motion on all 80 layouts. The thin stroke varied slightly by browser. No physical devices or screen readers were tested.

### Last Archives pick, review and private looks · December 21, 2026

- Run `CASE='archives-(last|large)|peek|stack' node --experimental-strip-types tests/audit/boardMotion.mjs` for the [last pick, eight-card reveal and private looks](tests/audit/boardMotionCases.mjs). All 80 emulated Chromium and WebKit profiles passed. Both seats and preferred hands cover a private choice, a public look with concealed faces, inspection of a moved copy, an immediate action on the last card, and a noninteractive exit. Reduced motion leaves the review and actions available. Clipping the Archives fan to the mat fixed an inaccessible View all on a hinged screen with the seats below the mat.
- The 86 focused Archives, pool, puzzle, recovery and printed-rule checks passed. The 50 engine checks also passed on Bun. The 35 peek, decision metadata and public receipt checks covered unobservable choices, redacted replays and private selectors. The event history checks and affected card scenarios also passed.
- The 17 focused receipt checks included cold resume. Six Archives cases across both seats and all 13 languages produced 156 log captions with the correct copies and no duplicate visibility entries. The full `audit:log` stops in the PSI evaluation after Spin Doctor removes the last card from a remote. The same crash occurs on the unmodified baseline at step 48 of `receipts/nrdb97711/worlds26-02-runner/16`.

#### Rendering a completed breach

Headless Chromium 149 at 390×844, DPR 2 and normal CPU speed compared the prior ordered picker to the new effects on the same engine decisions. Four alternating fresh contexts per build took 18 requests and 10–11 layouts to mount. The median time to the second animation frame after DOMContentLoaded was 628 and 647 ms. This local board preview excludes production startup.

| Decision | Prior layouts | Revised layouts | Prior paints | Revised paints |
| --- | ---: | ---: | ---: | ---: |
| Steal with one card left | 13 | 12 | 225 | 180 |
| Host the final card | 11 | 15 | 71 | 72 |
| Flip eight cards | 103 | 106 | 242.5 | 247.5 |
| Opponent sees a public look | 12 | 13 | 166 | 171 |

The table gives median events in the first second after confirmation. With the existing successful-run animation hidden, the eight-card update used 12 and 15 layouts. The extra request was for an SVG. No frame interval exceeded 30 ms in these samples. The host was busy, and physical-device performance and screen reader behavior remain untested.

### Ordered Archives Quick picks · December 21, 2026

- Run `CASE='score|archives-(picks|tools)' node --experimental-strip-types tests/audit/boardMotion.mjs` to exercise both [Archives pickers](tests/audit/boardMotionCases.mjs). The walkthrough covers the help tooltip, individual and grouped reordering, canceled drops over Access all, signed actions on specific copies, a noninteractive departing row and a new offer in the same open dialog, and an ordered batch on Enter. The 382×580 cover returned from 669×867 with its order intact. The 80 profiles used both seats and both preferred hands in German, plus reduced motion. Chromium used touch drags on touch profiles. WebKit used mouse drags and touch taps. A Chromium 844×390 timeout on expanding copies passed on retry. The final help placement and moving-target adjustment passed a separate nine-profile check.
- The [Archives walkthrough](tests/audit/archivesQuick.mjs) exercised tool selection, affordability, a pause before a decision, and a newly facedown card. All 13 languages passed on the 320×568 and 568×320 screens in both browsers before the subtitle moved to the tooltip. The final picker was also checked in English on the Duo cover and desktop. These are emulated screens without physical-device or screen-reader coverage.
- All 22 focused tests in `tests/engine/archivesQuick.test.ts`, `tests/ui/archivesOrder.test.ts` and `tests/ui/scoreReadiness.test.ts` passed. A local board with both Host and Remove kept the displayed order after hosting one copy, then removed a different card immediately.

#### Rendering during access

Headless Chromium 149 at 390×844 and DPR 2 compared three builds of the same board at normal CPU speed. One reopened the picker after each tap, one retained it, and one added the row transition. Each used a fixed 120 ms response delay. Both later builds kept the picker open for 30 of 30 confirmations. The first build reopened it every time. Surviving rows kept their DOM nodes in the final build.

| Median per action, in build order | Group loses one copy (20 per build) | Whole row leaves (10 per build) |
| --- | --- | --- |
| Layout events from tap through confirmation | 7.5 → 4 → 5 | 6 → 4 → 5 |
| Paint events after confirmation | 27 → 10 → 10 | 25.5 → 6 → 17 |
| Confirmation render time (ms) | 15.1 → 6.7 → 7.3 | 14.4 → 6.0 → 7.6 |
| Initial mount time (ms, two fresh pages per build) | 94 → 100 → 126 | 94 → 103 → 94 |

First-mount samples were small and system load was high. Use event counts to compare rendering work. These measurements exclude network startup. A separate drag check counted four layouts before release in each of four 60-step drags across four rows.

A matched comparison with the board before all six effects used 11 decisions, four times each. First board mount took nine layouts in both versions. Over 750 ms after a move the animations added zero to three median layouts per case. Sliding a mask over a fixed gold outline then cut score readiness from 167 to 55 median paint events in six trials per build, with 11 layouts in both. The compressed board preview scripts and styles grew by about 10 KiB in total.

### Archives, peeks and board feedback · December 21, 2026

- The [board walkthrough](tests/audit/boardMotion.mjs) used 14 [engine positions](tests/audit/boardMotionCases.mjs) in German on all 80 Chromium and WebKit profiles. Both seats and preferred hands covered Archives reveals, an immediate steal, score offers, full and partial prevention, power and virus counters, forced encounters and private R&D and Stack peeks. Reduced motion used the right hand. Restoring an earlier decision cleared the effects. The eight-card Archives spread ran separately. Three Chromium timeouts passed on retry.
- Taps and clicks during the Archives flip submitted the chosen copy. Switching to **One at a time** kept the count without repeating the flip. A mixed pair showed which copy was newly faceup when expanded. A pending choice survived resizing from 382×580 to 669×867 and back in both browsers. Enter confirmed it. An English preview also exercised the original and updated boards side by side.
- Of 640 counter checks, 150 skipped the flight because a card was clipped or covered. Entering a forced encounter kept the ice in view on short screens. The run marker stayed on the attacked server. These checks used emulation. Physical devices and screen readers were not exercised.
- All 101 focused tests passed in `preventionChoices`, `damageEvents`, `replayFile`, `publicPileBatches`, `deckPeek`, `scoreReadiness`, `boardChanges` and `runBranch`.

### Recurring credits and hosted cards · December 21, 2026

On the [80 responsive profiles](#responsive-ui-checks), both seats and both hand settings passed 960 split payments and refills on the board, in the fan and on a closed tab. The Runner installed Mimic using Sahasrara. The Corp rezzed Enigma using Mumba Temple. Each spent one or two recurring credits and paid the rest from the pool. Seventeen early ribbon checks needed a retry after the board finished scrolling. All 320 open-fan receipts fit without covering a card or Close. Fourteen used the fan title. This walkthrough used two sources. Longer names and more sources may still need ellipses.

On 16 profiles, 96 opposing-seat checks kept the draft private, 96 reduced-motion checks skipped the effects and 32 German receipts fit. Both browsers preserved the open fan and draft through a language switch and a resize from 382×580 to 669×867 and back. Enter confirmed the payment. The checks used simulated, hit-tested input, with browser taps and keyboard input during the resize.

Another 1,280 checks across the 80 profiles covered repeated hosted advancement, a hidden agenda and a purge on two copies hosted on one ice. Closing the fan during an effect left no orphaned trail or tally. These used programmatic clicks. The checks used emulation without a physical phone or screen reader.

Five paired cold loads used the same English Standard Corp opening hand in Chromium 149 at 390×844, 3× scale, 4× CPU slowdown, 150 ms latency and 1.6 Mbps with caching disabled. The median time until Keep was tappable rose from 8.861 to 8.916 s. All five card faces decoded at 11.807 and 11.836 s respectively. Keep succeeded in all ten runs. Opening JavaScript and CSS grew from 1,452,807 to 1,453,932 bytes gzipped with no extra requests. The comparison used `6eb7a98ad` with concurrent ability badge styles matched to within 5 compressed bytes. Host load varied.

For warm updates, compare the same placements and automatic payments with art decoded. The Runner had the fan pinned. The Corp source was directly in the server root. Headless Chromium 149 on an M3 Max used Metal compositing and rasterization. After warmup, four alternating pairs per action and viewport gave 64 traces at Steady speed. The table shows medians before and after, counting layouts and cumulative paint in the 1.8 s following each update.

| Metric | 1440×900 | 390×844 touch |
| --- | --- | --- |
| Synchronous board update across both actions and seats | 7.05 → 7.35 ms | 6.95 → 7.65 ms |
| Layouts on fan payment | 28 → 28 | 27 → 27 |
| Layouts on fan refill | 8 → 6 | 8 → 6 |
| Paint on fan refill | 2.95 → 1.08 ms | 4.44 → 2.67 ms |
| Layouts on root payment | 20 → 21 | 20 → 20 |

Both builds stayed at or below 16.7 ms for the 95th percentile of active compositor intervals in each run. On phone fan refills that percentile rose from 8.3 to 16.7 ms with fewer active intervals and no dropped or partial frames. No active gap reached 50 ms. All stamps and ribbons cleared. These are offscreen measurements with phone geometry. They do not measure display delivery or phone hardware.

The phone root payment initially took more main-thread task time (103 → 131 ms). Four more pairs with reversed tab creation and starting order went the other way (156 → 124 ms). Across eight pairs the medians were 130 and 127 ms. Every run took 20 layouts. The 165 focused projection, receipt, counter and replay tests passed.

### Cost and effect on one card · December 21, 2026

- [Ability badges](tests/audit/abilityBadges.mjs) passed on all 80 Chromium and WebKit profiles in all 13 languages, including both input modes and the folding and safe-area overrides. The check reads 20,800 visible offers on single and duplicate cards and sends 2,080 simulated commands, alternating which side is pressed. It checks the whole caption and glyph bounds for clipping. Hit samples stay inside WebKit's overlay scrollbar. The override group finished on retry after a browser stall.
- [Counter payouts](tests/audit/counterPayouts.mjs) also passed all 1,040 combinations. A mouse check on each desktop profile pressed both halves of the raised rear copy, then the same point after the copy lowered. All three commands went to the displayed card. Another 96 command checks passed on hosted Cache, stacked Corp assets and rotated ice in Japanese and Russian at 320×568, 568×320 and 1440×900.
- The badge fits the translated effect and price into the available width. The cost points right when both fit and down when they stack. On a 390×844 WebKit board, Cache's badge covered 17% of the card, down from 37%. Japanese and Russian Install and Italian and Russian Derez showed the complete caption. The click, counter and sacrifice symbols share the same action as the effect.
- A separate check of 57 single-click and 33 other priced offers on narrow cards found no clipped content in either browser, across all languages and both direct and review styles. The narrowest 44px Corp strip condensed Japanese Install to about 56% of its normal width. Full terms remain available on the card and in Inspect. These were emulated layouts, without physical device or screen reader testing.
- 78 focused tests passed for card intent, counter exchanges, repeats, board controls, change summaries and receipts. The Corp's ability on Vipaka now says Trash. All 12 Reboot breaker tests passed. The opening JavaScript and CSS totalled 1,452,655 bytes gzipped, up 1,003 bytes from `089831564`.

#### Keeping the illustration clear

- Upright ability badges sit along the bottom of the card or just above the counter rows. On a 390×844 WebKit board, this moved the badge down 21 CSS pixels on Self-modifying Code and Data Dealer, and 2 pixels on Cache and Study Guide. The artwork and card buttons retained their original size. Rotated ice keeps its exposed edge.
- [Ability badges](tests/audit/abilityBadges.mjs) now checks the entire badge against Inspect and the top of the highest counter, including the strength shield. A live first power purchase creates a third stat on Study Guide. The check confirms all three values, the same card dimensions and both halves of the updated command.
- The badge and repeat-payout checks each passed all 80 emulated profiles in 13 languages. The badge check covered 20,800 offers and 2,080 presses. One WebKit menu closed unexpectedly after resizing to 951×585 and passed on retry. The payout check now waits a frame after resizing. All 16 Chinese Duo cases passed again after that change.
- The final spacing for two or more counters passed a separate English check on all 80 profiles, including double-digit balances. Another 216 presses on hosted cards, Corp roots and rotated ice reached the intended command. Raised duplicates kept clear of their neighbors' counters in 144 cases. On the smallest desktop cards, Inspect can shrink to 24px and sit flush with the badge. These checks used emulation. All 19 card intent, counter exchange and repeat tests passed.

#### Inspect with keyboard focus

- A follow-up in all 13 languages found that the gold ring around Inspect could cover 5.25 CSS pixels of the cost. The ring now sits inside the rig control. The button and badge keep their size and position. The badge check includes the visible focus outline and rejects even subpixel overlap with the circular control.
- Crypt and Hemorrhage came closest on crowded 1280×720 and 1366×768 boards in both browsers. The gap to the full Inspect target was 0.09 CSS pixels at rest and 0.10 on hover or focus. These look flush. On a 951×585 Duo, a stacked Study Guide with three double-digit values on two rows cleared Inspect by 0.98 pixels. The badge cleared the nearest counter by at least 4 pixels in all three examples.
- The updated badge check passed all 1,040 emulated profile and locale pairs, with 20,800 offers, 2,080 focus checks and 2,080 signed commands. A separate run covered Crypt and Study Guide with balances of 12 at rest and in focus across the same matrix. On both tight desktop sizes, hit tests one CSS pixel inside either side of Crypt's boundary reached the correct control in both browsers and all languages. Physical devices were not tested.

### Card shortcuts, repeated uses and cost badges · December 21, 2026

- A separate sweep checked 9,360 badge previews across the same 80 profiles and 13 languages, rotating through nine sample abilities for 1,040 board presses. The amount, cost glyphs, accessible prices and signed command all matched. After switching to compact numeric payouts, the permanent payout check also passed its new amount and glyph checks on 15 profiles in English, German and Russian. Narrow cards can shorten Install in Japanese and Russian and Derez in Italian and Russian. Inspect shows the full wording.
- The [counter payout check](tests/audit/counterPayouts.mjs) passed on all 80 emulated Chromium and WebKit profiles in all 13 languages. On the second of two Caches, it presses the card, the inspected ability and the right-click command through exhaustion. It checks a press queued before the receipt, fresh keys, the remaining balance, the disabled reason and a fourth press at the same point. On two equally funded Gorman Drips, a quick tap redirected to the other copy after the first trashes itself cannot fire. A later deliberate tap works.
- Native clicks, taps and keyboard input passed 42 menu checks at 1440×900 in English, 390×844 in Japanese and 568×320 in French. Opening a new prompt, changing the deciding player, skipping a revision and pressing Escape before the receipt all dismissed the menu. Repeated Corp income and Runner power purchases kept the original tap point on seven sizes in both browsers in all languages. On short landscape in Polish, a singular counter label shifted the button center about four pixels.
- 986 focused interface, engine, ruling, match and AI tests passed. All 4,576 constructed targets passed without changing the reviewed outcomes. Coverage includes saved decisions, shared counter sources, granted abilities, newly available breaks, extra payments and multiple modes. Browser checks used emulation. No physical devices or screen readers were tested.

**Performance.** Compared the Pass and Continue panel and fixed balances at `dd14555a9` with `034ad193d` on an M3 Max in Chromium 149. Across ten actions on a busy 390×844 board, both builds needed 114 layouts. Warm runs dropped no frames. Gzipped opening JavaScript and CSS grew by 1,162 bytes (0.08%). Two English cold loads per build at 4× CPU slowdown, 150 ms latency and 200 kB/s gave median playable times of 10.01 and 9.37 seconds. Heavy concurrent load and small samples limit the timing comparison.

Compared the priced shortcuts with `93f619494` under the same phone conditions. Three interleaved trials per build gave median playable times of 9.22 and 9.41 seconds. Five cards decoded by 12.12 and 12.32 seconds. The new runs ranged from 8.93 to 10.40 seconds to playable. Each of four three-payout desktop trials needed 24 layouts. Both builds had four frame gaps above 16.7 ms and a worst gap of 41.7 ms. Dropped frames rose from one to two. These runs preceded the numeric caption change. The final gzipped JavaScript and CSS totalled 1,451,652 bytes, up 1,339 (0.09%) from the baseline.

### Pass, Continue and balances · December 21, 2026

The [full-run browser check](tests/audit/runProgression.mjs) plays both sides of a run past two pieces of ice and steals an agenda. It checks every stop and wait in Smart timing with the controls on the right and Always pause with them on the left. It measures the progress button, credits and hand size, checks nine points inside the original hit area, and compares each dispatched command with the seat's actual offer. An unavailable command must explain why and have no action or shortcut.

- All 80 emulated profiles in Chromium and WebKit passed in all 13 languages, including both folds, short landscape, safe areas and mixed input. That’s 4,160 seat walkthroughs. The check uses reduced motion, real engine projections and synthetic pointer events 75 ms apart. Reruns used a longer navigation timeout when the laptop was busy.
- Clicks and taps in both browsers verified the live-subroutine warning and the disabled tooltip at 1440×900, 390×844, 568×320 and 382×580. Both-seat encounter and multiplayer approach and turn walks passed in Chromium at the first three sizes. These samples supplement the synthetic runs. No physical device was used.
- The regular checks and rules build passed in an isolated checkout. All nine asset tests and both multiplayer pass recovery tests passed with standard timeouts. The optional broader server suite was stopped after timeouts under concurrent load.

Each report is a snapshot of a particular change. Counts of unpublished entries, card coverage, profiles and timings can differ between reports in the same release. Use the newest relevant result and retain its limitations.

### Reopening a finished match · December 21, 2026

- [Retention and rewind tests](tests/server/reopenExpiry.test.ts) covered the exact deadline, multiplayer consent, live and reopened games, both seats’ playback, reported forks, totals, link revocation during cleanup and a damaged recording. Puzzle tests covered fresh attempts and retained solve credit. Two successive worker runs on a disposable database compacted only eligible finishes.
- On the local checkout, 61 finished matches went from 3,464,739 to 2,463,189 compressed frame bytes. Cleanup removed 4,197 decision rows. A cold read verified all 4,302 retained positions with no engine image or live offer. These counts exclude PostgreSQL overhead. Save preflight found zero blocked games. Seed 555531 passed with 162 decisions, reversed restored menus and 163 playback frames.
- Both seats passed in all 45 Chromium and 35 WebKit profiles with the development bundle, rotating languages and opposite hand preferences. Checks included resizing, approval, expiry with a proposal or picker open, chat, sharing, rematch, playback and puzzle restart. The matrix simulated expiry with reduced motion. With the split bundle and motion enabled, the timer and reload passed at 568×320 and 1280×600 in both browsers. Some browser loads needed retries. Physical devices and screen readers remain untested.

### Playing card abilities across save and resume · December 21, 2026

- At `b26a2a357` the 5,302 engine and ruling tests reached 468 of 2,977 executable effects and submitted 288 of 2,889 reviewed answers through a current-pool match. This comparison excludes other suites. Automatic resolutions have no submitted answer.
- The [live match audit](CARD_AUDIT.md#live-match-tests) checked 20,147 moves in 2,443 scenarios. It reached all 2,977 effects, 2,890 reviewed answers, 10 additional answers and 1,555 in-game properties. Marcus Batty now owns its subroutine question. Choosing either of Tithe's two rows replaces the old single-row witness attributed to Ice Wall.
- For all 2,342 answer categories offered with a distinct alternative, substituting a legal alternative failed an assertion in the match test file. The separate omission and answer audits still check 4,576 rules and 2,890 answers.
- [Archive tests](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/server/position.test.ts) refreshed an old unpaid encounter on resume and rewind, rejected stale keys and finished a split payment without double-charging. Local preflight checked 82 games with zero blocked. Reversing restored menus in four games from seed 555531 checked 841 decisions and 845 playback frames without errors. All 54 bundled solutions passed the timing migration comparison before their version changed.
- Checked the seat projections, generated messages and all 12 translation catalogs. No board component or layout changed. This pass did not repeat browser walkthroughs of each card.
- The build and full test suite passed with 10,402 tests and no skips. The full run used five concurrent workers. The local server served the rebuilt JavaScript, styles and manifest on port 4310.

### Checking card decisions before answering · December 21, 2026

- On `d3c06c75e`, the MKUltra encounter fixture broke both Caduceus rows for 3 credits. All four rule mutations were detected, yet saving at the first row choice failed. Restoring the old priority guard in a temporary run now makes that same fixture fail at the pause. The [shared driver and card audit](CARD_AUDIT.md) check the chain of resolving rules before it unwinds.
- Five archived movement witnesses for MKUltra, Black Orchestra and Paperclip now use a current match that reopens the boost, optional break and reaction. Kept the archived movement test. The Otoroshi access witness now checks that the Runner avoids paying 3 credits and can independently decline or pay the remote access and steal costs. Kept the earlier access ruling test and frozen recordings.
- Reopened nested subroutine choices, prevented tags, secret bids, repeated agenda abilities and chained hardware installs. Checked declines, both seats, costs, duplicate hardware triggers and a forged trash target. Used real subroutine sources in the fixtures that previously omitted them. Reopened multi-batch counter payments and checked that an unexpected cost or duplicate row cannot continue the plan.
- [Pool 9](REPLAY.md#an-update-while-someone-is-choosing) prices an activation that can boost and break before the Runner chooses any rows. This interpretation of Midway Station Grid and Interrupt 0 follows the card text and [Comprehensive Rules](https://rules.nullsignal.games/) 1.16.10b, 9.5.6a and 9.5.7b. Rule 9.11.4a covers a restriction on the source of credits. Tested unaffordable offers, restricted and split payments, Paperclip's X and the old pool 8 prices.
- All 7,956 tests, the build, the release catalog and 12 translation packs passed. The card audit retained all 4,576 rule checks and exercised 2,355 answer branches. It checked 13,841 pauses with 19,937 enclosing rule checks and routed 19,136 decisions across 2,635 designs. Repeated interactions count each time. Other chains can still go untested.
- All 82 local save preflights passed. With continuation checks and reordered menus, seeds 555531 and 555532 made 473 decisions and replayed 475 frames without errors. The restarted local server served the built script, stylesheet and manifest.
- Checked prices for Revolver, Audrey v2, Paperclip, Blackat, Switchblade, Dai V and Endless Hunger across 80 Chromium and WebKit profiles, all 13 display languages and both hand layouts. English taps and clicks submitted the signed choices and charged the displayed amounts in the corresponding matches. Used emulated boards. Physical devices, keyboard navigation and network delays were outside this pricing check.

### Combined icebreaker abilities · December 21, 2026

- Reproduced a save failure when an icebreaker started below strength and reached a subroutine choice during the same activation. Replayed both affected positions locally and verified that either answer could be saved and reopened.
- Exercised MKUltra, Black Orchestra and Paperclip through payment, declining and accepting the break, and reopening Hippo’s reaction. Checked both seats and the spectator view, a single payment, the discarded ice and identical final frames with and without reloads. Ordinary boosts and choices attributed to the wrong card still failed validation.
- All 7,937 tests passed. The card audit covered 4,576 constructed cases and all 2,355 choice branches. Investigated a change in which test exercised Hippo’s decline. The new regression now verifies that accepting the reaction trashes the ice, preserving the existing evidence for declining.
- The route audit checked 18,983 decisions across 2,635 designs with no errors. The build, release catalog, all 12 language packs and a seeded game with continuation checks and reordered menus passed.

### Release notes, hosted cards and repeated encounters · December 21, 2026

- Checked the release catalog against live build 268. Rehearsed publication and restart in disposable PostgreSQL tables with the 241 published IDs. The 55 pending IDs produced one 19-bullet entry without changing earlier builds. Checked the title and every bullet in all 12 translations.
- Exercised the build badge and native dialog with the pending highlights and seven earlier builds in all 80 browser profiles. Checked read status, keyboard and touch, history expansion, scrolling, dismissal and focus return. At 568×320, Close was 1,091 px above the viewport after scrolling. It now stays 17 px from the top. The fixture mounts zero hidden bullets on open, down from 11. Rotated with the dialog open in Chromium and WebKit in German. Covered local, offline, maintenance and refresh states, including reloading.
- In both seats at all 80 profiles, inspected, replaced and removed Currents and Lockdowns, including both at once, the warning action and recurring credits. Switched among all 13 languages with the inspector open on phone and desktop in both engines. In Chromium at 390×844 and 1440×900, selecting a hand card and pressing Escape with both banners present went from six banner renders to zero. Both versions took three layouts.
- Removed the first, middle, last and only hosted card at all 80 profiles. Focus followed the remaining cards or returned to the host. At 594×406 and 594×460 the fan initially showed six complete cards, up from zero. The wider row still fit at 594×478. Rechecked 27 actions with animations on and two advances with both preferred hands. In 20 paired reduced-motion measurements at 320×568, 594×406, 594×478 and 1440×900, both builds took four layouts and nine style recalculations per removal. Animated median layouts varied by one in either direction.
- Reopened a hosted install from Archives before deciding whether to reveal Stoke the Embers. Verified credits, advancement and the Runner’s view for both answers. Tested repeated encounters with growing credit pools, tags and counters, finite payments, breaking ice and damage. Across 12 seeded games at three difficulties, all 2,407 decisions and recommendations matched the previous bot. Replayed 525 frames across three restore checks.
- Compared five interleaved English cold starts per build against `9899b50ef` in headless Chromium at 390×844, 4× CPU slowdown, 150 ms latency and 200,000 B/s. The script and stylesheet grew by 284 bytes on the wire. Median time to an actionable Keep went from 8,770 to 8,764 ms. All five card faces decoded at 11,746 vs 11,852 ms. The new art times fell within the earlier 11,686–12,016 ms range. Two traces per build showed the same 16 requests apart from the new script and style hashes. These were emulated browsers on a local server. Physical devices and screen readers were outside this pass.
- The catalog, build, type, language and decision checks passed, along with all 7,936 tests, 5,282 card cases and the 230-game log audit. Verified the served script, stylesheet, server version, release and all 12 language packs on port 4310 after restart.

### Ready agendas and repeat advances · December 20, 2026

- Reproduced a 7.8 px shift of the fan on the last advance at 1440×900 and 5.7 px at 390×844. With space reserved for the scoring cue and End turn, measured zero change in the fan and agenda slot bounds through both advances. Sampled animation frames with two or three starting clicks in Chromium and WebKit at those sizes, 594×368 and 568×320. Retested the preferred hand, German text and safe areas after adjusting the direction of the reservation on short landscape screens. A taller decision can still require a new position.
- Verified commands at all 80 browser profiles, both preferred hands, and 14 crowded German layouts. Covered hosted and root cards, direct Score on Hostile Takeover, right-click Advance, both choices on Project Atlas, Quick Play off, keyboard and mixed input. Three timeouts passed on retry. Also switched languages and resized between Duo displays during review. In both browsers a mouse press spanning the Advance receipt by over 350 ms sent no Score. A fresh press scored.
- Checked both Project Ares printings with no Runner cards, three cards and enough counters to trash all three. The agenda’s own rules determine whether clicking opens review in every case. The hint stays private to the Corp. These checks used emulated browsers. Physical devices and screen readers were outside this pass.
- Ran all 30 hosted walkthroughs and rechecked selective breaks at 82 browser configurations. Corrected an unnecessary shift as Djinn shrank from three cards to two. The surviving cards moved at most 0.1 px when the last of three left. The full sweeps used reduced motion with targeted full-motion retests after placement adjustments.
- Release history, build, language and type checks passed. The 7,935-test suite and card audits started before the change to a fixed shortcut per agenda. Both passed. Reran 67 agenda, control and replay tests and 21 server playback and media tests after the final changes. Replay boards omit the hint. The opening script and stylesheet grew by 357 gzipped bytes compared with `62137b19b`. Verified both files and all 12 language packs on port 4310 after restart.

### Interactive hosted cards · December 20, 2026

- Checked the shared fan for both seats across the 80 browser profiles, including ice, server roots, rigs and the inspector link. Covered hover, pin, tap, keyboard, right-click, review with Quick Play off, unrevealed Corp cards and duplicate programs. Tested all 13 languages on a 320×568 phone and a 594×368 Duo. With normal and delayed command receipts, rapid presses advanced twice. A fresh press scored the agenda. The local review board now uses the usual artwork resolver. Gorman Drip’s 300×420 thumbnail stays on the board and inspection requests the 750×1050 printing.
- Reproduced a fan covering the subroutines after inspecting a breaker at 440×600. Reserved the decision controls for both the fan and its hover preview. The preview can be omitted in tight layouts. Explicit inspection and long press still work. Retested the inspector link after its first action removed the link, and the task after its artwork loaded on tablets. Selecting a subroutine and switching between two eligible Botulus copies preserved the target. Activating one spent its counter only. Both seats kept the encounter readable.
- Tested the pre-removal position, trash animation and reflow at all 80 profiles. Checked interrupted and reduced motion, rapid consecutive trashes, the last card leaving, scoring a concealed agenda and installing a stored program onto ice on desktop and phones. An empty fan holds its painted bounds through the fade. In a follow-up to the placement changes, the first frame and interruption checks passed in Chromium and WebKit at 1440×900, 390×844 and 594×368.
- The inspected encounter passed 1,640 measurements across 82 browser configurations and both preferred hands. The fan kept at least 6 px clear of the decision controls. It moved by at most 1 px while selecting and paying for a partial break. It can move on first inspection and after the last break. The final placement changes received targeted tablet and fold retests. WebKit briefly retained its old bounds on a 382×580 resize before refitting. Physical devices and screen readers were outside this pass.
- Compared Steady Gorman Drip self-trash with and without the fan motion snapshot in headless Chromium. Used the same open fan, both seats, 1440×900 and 390×844, one warmup and the median of three 1.7 s updates per case. Enabling fan motion added 1–2 layouts and 2–4 paints over the whole update. Cumulative paint time changed by −0.17 to +0.12 ms. There was no layout on every frame. Timings were under load.
- Release history, the type and language checks, build and all 7,932 Node tests passed with disposable PostgreSQL. After adjusting placement and selective breaks, reran the checks, build with the verified media manifest, media tests and [30 hosted walkthroughs](tests/audit/hostedSequences.mjs). The restarted server on port 4310 served the exact script, stylesheet and all 12 language packs. Chrome reconnected.

- Alternated three cold English Standard Corp openings per build on an emulated phone in Chromium 149. Compared with `44d891557`, gzipped JS and CSS increased by 4,012 bytes (0.28%). Median time until Keep was tappable went from 8.743 to 8.772 s. All five cards decoded by 11.709 and 11.724 s respectively. Machine load varied.

### Hosted installs and Current reminders · December 20, 2026

- Checked both seats in projected positions across the 80 Chromium and WebKit profiles, including the short landscape and Duo layouts and both preferred hands where applicable. Covered a facedown install from HQ, hosting from the grip, a heap install via Clone Chip and a program leaving Paule’s Café before an ice choice. The Corp kept its hand position and the Runner saw an anonymous sleeve. Checked serialized Runner and spectator views for the secret printing and old hand handle. Visible hand and host positions survived choices and replay. Replays start at the hand even when the original move was a drag.
- Retested drags with the hand scrolled away and the first landing on a moving rig. A fit change initially left a passive viewer’s host position stale on two tablet sizes. After the fix, measured takeoffs were within 2 px on both. One drag on a stacked fold passed on retry. Tested reduced motion and keyboard interruption on desktop and phone for all four moves. Used mouse input for WebKit drags. An offscreen hand can use the public hand indicator.
- Tested replacing and removing a Current, a concurrent Lockdown, credit counters, inspection during a choice, rotation, Escape during the reveal and reduced motion. Retried two stacked fold cases with the game’s navigation space. Checked every Current printing in the 12 language packs and switched between English and all 12 translations with Targeted Marketing and Media Blitz open at 320×568 and 1440×900. Long labels can shorten in the banner. Inspection shows the full rules and chosen card. These checks used browser emulation. Physical devices and screen readers were not tested.
- Compared Steady motion with `1a5eed30d` in headless Chromium at 1440×900 and 390×844 for both seats. Discarded the warmup and took the median of three updates for each case. Across both directions of Current replacement, the 2.55 s update changed layout counts by −1 to +1 and added 1–8 paint events. Expanding the empty banner with a transform saved 62–66 paint events compared with animating its clip. Over a 1.35 s second install onto RecStudio, the full flight added 0–3 layouts and 70–125 paints, about 1.6–3.6 ms of cumulative main-thread paint time. Neither transition caused layout on each frame. Counts cover the whole board and timings were under load.

- Compared three interleaved English Standard [cold loads](COLD_LOAD.md#reproduce) per build. Keep was available in 8,834 → 8,972 ms at the median (ranges 8,764–8,846 and 8,933–9,095). Five opening cards decoded in 11,829 → 11,895 ms at the median. Keep succeeded every time. The script and stylesheet grew by 1,793 bytes with gzip level 9 and 1,525 bytes with Brotli quality 6. These six samples under load do not isolate the cause of the slower start.
- The full build, type and language checks, release history and 7,930 Node tests with disposable PostgreSQL passed. The card audit covered 2,635 designs and 18,956 decisions. The log audit passed across 230 games, 54,851 decisions and 219,404 views. Seed 555531 passed continuation and menu reordering checks. After tuning the reveal, reran the build with the verified media manifest, UI checks and media tests. Verified the restarted server on port 4310 served the exact built script, stylesheet and 12 language packs. Chrome reconnected.

### Hosting, encounters, flips and Currents · December 20, 2026

- The build, release catalog, 12-language checks, card audit and all 7,929 Node tests passed locally. The suite used five workers and disposable PostgreSQL schemas. Reboot Greenhouse places five counters and historical Greenhouse places four. Old setup, flip and target keys still work. The only changed choice witness substitutes a different Ice Wall for the chosen copy. The second copy in the new test makes this a stronger check than omitting the effect.
- Used projected engine positions in Chromium and WebKit at all 80 profiles above, including both preferred hands where applicable. Tested both seats, hosting by tap and drag, replacement review, private sleeves, crowded roots, nested attachments, inspector actions and ice sockets. Exercised Viktor on Awakening Center and Herald on access, selecting, clearing, paying for one break and letting the other fire. Checked encounter and break motion separately on desktop and phone. The Runner's selection stays private.
- Tested Biotech, SYNC, Caterpillar, reversible hardware, the Pulse split and a Current beside a Lockdown. Covered interruption, reduced motion, inspection and rotation, including German choices and a long translated Current title. Checked On the Trail's credit count and reverse face, rapid Current replacement and removal. On short screens the split panel can still move as an extra row appears. Its button stays in place within the panel.
- Some first attempts hit the adjacent card in the fan, the tap guard or a browser timeout. Retried with exposed card areas, separate taps and the table's normal safe-area wrapper. All affected profiles passed. These were desktop browser emulations. Physical devices and screen readers were not tested.
- Compared with `869fc3a6d` in headless Chromium with GPU compositing and rasterization. Isolated turns produced no layouts and two paint events in the first 375 ms, then one layout at cleanup. For the entire 510 ms board update, median layout counts for SYNC, Caterpillar and Subsidized Processor changed from 5, 11.5 and 14 to 6.5, 14.5 and 17. Median paints went from 18, 176 and 274 to 26, 202.5 and 278. Each comparison used three warm samples per seat at 1440×900 and 390×844. Other effects run concurrently and these counts do not measure display frame rate. Layout and render counts for 24 Pulse transfers matched the baseline.
- The [cold-load benchmark](COLD_LOAD.md#reproduce) used three interleaved English Standard loads per build. Median time to Keep was 8,673 → 8,687 ms, and all five cards decoded in 11,770 → 11,666 ms. Keep succeeded every time. The ranges overlapped. The first attempt timed out because the baseline server rejected symlinked assets. All six measurements used real asset directories. The main script and stylesheet together grew by 2,284 bytes at gzip level 9 or 1,951 bytes at Brotli quality 6.
- The log audit passed across 230 games, 54,851 decisions and 219,404 views. The restarted server on port 4310 served the exact hashed script and stylesheet. Chrome reconnected.

### Comparing both run exits · December 20, 2026

The [match study](bench/access-exits/README.md) compares playing strength on fresh shuffles against a fixed Hard Corp. One secondary deal in each study stalled for both pilots and is retained in the data. After the [separate fixes](bench/access-exits/deployed.md), both games finish. A regression test checks that the Corp still repeats an encounter if it can flatline the Runner.

All 7,924 tests passed in the full run begun at `af0941e01`. After the last stall fix, all 1,166 AI, bot-memory, Skirmish preset and recording tests passed on the final source. Both persisted match tests passed too. Two socket tests that timed out under load in an earlier run passed on retry and in the full run. `npm run check` and the append-only release-note validator passed.

The [restarted local build](bench/access-exits/service.md) returned the same decisions as the source on all 701 sampled inputs in Chromium. In the two [persisted Adam games](bench/access-pairs/README.md#did-the-saved-game-make-these-choices), reconnecting before each run movement reproduced all 350 menus and all 192 Runner choices. Both readers in that comparison could open all three perspectives.

Recording those games exposed a hosted install that prevented the server from saving the Corp's move. After the fix, the [install and replay](bench/access-pairs/service.md#hosted-corp-installs--december-20-2026) worked in all 80 browser emulations, including short landscape phones and all ten iPhone Duo layouts. The Runner's replay kept the installed card's name private. One longer replay at 600×600 timed out in German and passed on retry. The existing German Moves label overhung its button by up to six pixels in some layouts, remained legible and opened the list. Physical devices were not tested.

### Release highlights and contributor checks · December 20, 2026

- **Publication** · Compared the catalog with 241 IDs already recorded through build 268. In temporary PostgreSQL tables, the 44 pending entries and their new replacement produced a single 14-bullet release. Restarting preserved the entry and the prior build’s notes.
- **What’s new** · All 80 emulated profiles passed with the minified release dialog, real translations and simulated build history. Chromium and WebKit each covered English and all 12 translations across the matrix. Checked all 14 bullets, scroll bounds, earlier builds, read state, dismissal and keyboard focus after Escape. Used reduced motion. No live sockets or physical devices.
- **Chat and match log divider** · All 80 browser profiles passed in a local multiplayer table fixture with reduced motion. At 1440 × 900 in Chromium and WebKit, switching among English and all 12 translations updated the separator's percentage and both collapsed states. All 11 docked profiles exercised keyboard resize, collapse, reopen, drag, Escape and reset. The 69 compact profiles opened and closed chat, with draft retention on paired viewport rotations. No page errors or horizontal document overflow. Checked accessible names and ARIA values in the DOM. Physical devices, screen reader speech and live message delivery were outside this check.
- **Opening script** · Deliberate eager imports of the deck workshop, bot policy, a language dictionary and replay promotion failed the production bundle check. The split bundle passed.
- **Language** · Injected untranslated JSX children, an interpolated label and raw ARIA value and role descriptions. The source check caught each one.
- **Saved choices** · Reproduced a different source representation after restoring a rezzed card’s own trash trigger. The restored activation now matches and can complete the install. Seed 555531 completed 162 decisions and 163 playback frames, including a run with reordered menus. With a test-only change that signed the menu index, the unmodified order passed all 235 decisions on seed 8. Reversing the recovered menu caught a different outcome on the first decision.
- **Integrated checks** · Tested a clean export of `970b84768` plus these changes, excluding concurrent AI experiments. Release history, `npm run check`, `npm run build` and `npm run check:cards` passed. Verified 4,576 outcome targets for 2,014 designs, 5,272 cases and 18,917 menu decisions. The log audit passed across 230 games, 55,695 decisions and 222,780 seat projections. Server tests started before the media manifest existed were rerun after the build. All 168 focused media, publication, replay, recovery, event and interface tests passed. The full `npm test` suite was outside this pass.
- **Documentation and local preview** · Checked relative links and anchors across the game guides and archive. Matched the dependency notices against all 60 installed lockfile packages. Verified the local HTTP shell, script hash, WebSocket highlights and translated release strings in all 12 packs. No production changes.

## Ice encounter controls · December 20, 2026

- **The same target through repeated spends** · Reproduced a 29 px shift on desktop when Leech lowered Palisade to Rising Tide’s strength. On the updated table, all three controls kept their exact bounds through three counter spends, including the last one. Checked 2,080 encounters across all 80 Chromium and WebKit [profiles](#responsive-ui-checks), all 13 languages and both hands. Opened help and reasons, selected and cleared the row, then broke it. Six desktop and touch walkthroughs and four manual boost checks also passed.
- **Funding and charge** · In 1,040 Coalescence and Hyperbaric encounters, both subroutines, all three ability buttons and their inspectors kept the same bounds through funding and charging. Checked the independent full break and tapped unavailable choices without sending commands. Checked inspection targets and visible glyphs throughout the Leech sweep and rechecked price spacing in 182 cases.
- **Numbered instructions** · Checked one and multiple rows, limited targets, selection, paid breaks, fired and broken states, and the resolution recap in 1,040 isolated panel cases. Checked 10,400 firing and order choices across the same profiles, languages and both hands. Duplicate instructions kept their original numbers after a choice and after resuming. Standalone effects without an original position keep the subroutine symbol.
- **Matching abilities** · Checked 183 icebreakers against barriers, code gates and sentries. At one strength below a match, 243 cases explained the shortfall and three retained a legal combined boost and break. No mismatched breaker was advertised. The matrix excludes copied abilities and effects that only bypass, derez or prevent ending the run. The disabled two-click ability on Ansel 2.0 appeared exactly once with the correct explanation in all 1,040 panel cases.
- **Input safety** · Checked held and repeated presses across 80 profiles, plus 52 runs in both browsers and all languages on short landscape and Duo screens. A change of command could not turn a held press or a rapid tap into a new spend. Unchanged Leech repeats, free selection toggles, keyboard input and inspecting a card still worked. A deliberate second play in the same spot within 350 ms can require a fresh tap.
- **Regression checks** · `npm run check` and the full rules build passed on an isolated snapshot of these changes. Rebuilt the browser with the final price and inspector fixes. The two-seat Chromium scenarios in `tests/audit/runSequences.mjs` passed at 390 × 844, 568 × 320 and 1440 × 900. The strength and funding scenarios check every subroutine, ability and inspect button. They sample three points down each target and verify the points that were hittable still reach the same control after the move. Inspector glyphs must remain visible. Run this browser suite separately from `npm run check`. Port 4310 served the expected browser build and both bundle hashes.
- **Scope** · Browser sweeps used source bundles, emulated profiles, scripted input and engine projections. Some pane tests used controlled states, placeholder art and simulated key hints. Physical devices, screen readers and multiplayer latency were untested.

## Format details · December 20, 2026

- **Skirmish** · Checked all four dialogs on a source build across 80 emulated Chromium and WebKit [profiles](#responsive-ui-checks), including short landscape phones and every Duo layout. Expanded 640 set and card lists and opened 320 card inspectors. No row moved vertically by more than 2 px on expansion. Closing restored focus. Seven Chromium runs missed Space immediately after touch scrolling and passed individually after focusing the row and waiting 250 ms.
- **Deck and room setup** · All 30 walkthroughs on the minified build passed across both browsers and all 13 languages. Checked keyboard navigation and touch, including French and Spanish card text and rulings inside the inspector. Historical Startup omitted Elevation when it was outside the pool. Historical Eternal showed a points limit only for the selected points list.
- **External links** · Checked the NSG format guide, the edition updates and the Reboot Project. Opening a new tab preserved the selection without sharing an opener or referrer. Browser checks intercepted the destinations locally. Physical devices and screen readers were untested.

## Format picker tooltips · December 20, 2026

- **Responsive checks** · All 80 Skirmish [profiles](#responsive-ui-checks) passed in Chromium and WebKit on a source bundle. All 39 walkthroughs on the final minified build passed, including switching from keyboard to touch, all 12 translations at 568 × 320 and every Duo layout.
- **Controls** · Checked all four options in Skirmish, the workshop’s deck setup and multiplayer room setup. Hover, keyboard focus and a touch hold display help. A click, short tap, Enter or Space selects the format. Escape dismisses the tooltip before the menu. Arrow keys move between rows and closing the menu restores focus. Chromium’s accessibility tree included each option’s name, edition, checked state and description.
- **Touch** · Checked release after holding, tapping the open tooltip, tapping a different row, dragging and cancellation. In portrait the tooltip can sit outside the menu. In short landscape it can cover adjacent edition captions while leaving the active row visible. Chromium used browser touch input. WebKit used simulated pointer holds with native taps. Physical devices and screen readers were untested.

## Second release check since build 268 · December 20, 2026

### Games and card choices

- Reversed every live menu in one of two otherwise identical games. After fixing order-dependent answers and repeated priority prompts, all 5,525 decisions in 22 Reboot, Eternal and Standard games produced the same board and signed options. Also reversed 4,292 menus across 1,405 frozen positions with no change to the expected results. Validating 60 Longevity Serum picks against 67 options required 67 signatures, down from 4,020. An oversized batch required none.
- Tested 729 Corp designs on access from both HQ and R&D with two policies. Across 2,916 trials and 6,885 decisions, including 924 funding prompts, no tested view exposed an unauthorized physical copy ID. Checked all four ice with access encounters in 16 recordings from three perspectives, including installed ice guarding Archives and faceup ice in Archives. The Hard Runner also broke the ice in all eight central encounters with a suitable rig.
- The [card audit](CARD_AUDIT.md) now requires 142 answers to 87 Reboot-specific questions. Changing each of the 2,889 required answers in turn broke a gameplay assertion. All 1,725 scenarios passed with the original answers restored. All prior requirements and witnesses were retained.

### Responsive checks

The following passed on all [80 Chromium and WebKit profiles](#responsive-ui-checks), including short landscape phones, each iPhone Duo layout, mixed input and safe areas.

- **Access encounters** · Tested ice inspection, prices, warnings and selective breaks, including Audrey v2, Grappling Hook and Clone Chip. The waiting Corp and public spectator could inspect the ice without seeing Runner choices. Used real offers in an English table with reduced motion and applied captured commands to restored games. Imported a Herald replay and stepped through the break and back in the replay viewer. A test link highlighted the encountered ice from each perspective even when another copy guarded HQ.
  - With motion enabled on seven landscape and Duo configurations, highlighting caused no movement. Header positions settled within one pixel across two encounters. The soundtrack selected the encounter cue for both seats and spectators with playback muted.
  - Puzzles reopened the selected break and paid only for that row. All 188 focused puzzle, grip payment and ice tests passed with the gameplay audit enabled.
- **Effect groups** · Rapid repeated clicks moved one Pulse effect. Keyboard input, intentional moves, empty groups, inspection and sending a split passed. Refresh and fold preserved the draft. A new branch cleared it. Separate two-player socket checks with motion enabled covered undo, stale submission, damage and consent to rewind. Chromium at 660 × 659 needed another attempt after resizing in both board checks.
- **Room decks** · Rejection kept the seated deck and Recent unchanged. A successful retry updated both. Repairing an obsolete teaching preset also restored Ready. The four safe-area checks scrolled the button clear of the inset. At 390 × 844, 568 × 320 and 1440 × 900 in both engines, checked reconnect, a side swap from another session and external Skirmish deck edits with the picker open.
- **Language downloads** · Tested missing language packs, missing art and mismatched bytes across the 12 translations. Retried the English rules download and completed the same pending install. Checked rotation or folding on 60 touch profiles. A separate test stalled both headers and body past the 30-second limit and confirmed a fresh request on retry. Sampled late responses, reconnecting to a new build and rolling back in both engines. Obsolete packs and modules failed closed. Refresh restored the same game or workshop.

Signed-in desktop sessions also checked offline deck edit/delete conflicts in both save orders. Keeping the deck preserved its labels, star, archive state and recent use. Global label deletions remained effective. Two tabs kept six concurrent label assignments and a favorite. Switching accounts with edits pending exposed no private decks. Physical devices and screen readers remain untested.

### Upgrade rehearsal

- Read-only production checks showed build 268 (`11c045eef`), migration 23 and PostgreSQL 16.16. A separate PostgreSQL 14 cluster used restricted owner and runtime roles with 9,351 synthetic matches. Two concurrent initializers completed migrations 24 and 25 in 1.38 seconds. The old runtime kept its shared lock and wrote 152 times, with a maximum observed latency of 8.69 ms. All summaries matched. Local times do not bound production lock waits.
- Preserved the old build’s 63 decks, seven format IDs, 251 ordered naming choices and 56 built-in puzzle lines. Reopened a finished replay, resumed and rewound two older games, and rejected stale submissions. Read-only preflight of 82 local histories found one unchanged, 81 with refreshed keys and zero blocked. Build 268 cannot resume games that require the new pools. Check [rollback compatibility](REPLAY.md#rollback) before switching traffic.
- The local release rehearsal claimed 40 pending IDs and showed 14 highlights. Restart and rollback preserved the existing publication history. No production data was modified.

### Local release checks

- The production build, `npm run check`, append-only history check, 70 deployment tests and the media staging test passed. Bun passed 6,452 gameplay tests. Node passed all 751 server and media tests with the gameplay audit enabled. Repeated the nine serving and cache checks on the completed build.
- `npm run check:cards` verified 4,576 rules and routed 179,157 actions across 2,635 designs without errors. `npm run audit:log` checked 230 games, 56,569 decisions, 226,276 views and all 31 event types.
- Compared with the preceding local build, the main script grew by 456 bytes with gzip level 9 and 316 bytes with Brotli quality 6. The stylesheet size stayed the same. The restarted server on port 4310 served the matching hashed script, socket build and 12 language packs. Chrome reconnected. This pass did not measure cold-load time, run hosted CI or deploy.

## Release cleanup since build 268 · December 20, 2026

### Saved games and rollout

The live game and ledger showed build 268 (`11c045eef`) and migration 23. Its 613 designs match the ordered contents of pool 1. Unstamped positions use the match pin or, when neither has a pin, pool 1. Three batches of historical test positions predate the pins. The recovery test supplies their original pools in memory. All encoded positions and production examples remain unchanged. Two [pre-release checksums](REPLAY.md#compatibility-fixtures) reflect the newly hidden copy ID on one trace.

- Rehearsed the upgrade using build 268 and the new server on a disposable local PostgreSQL schema. The old server created three guest games and accepted a move after migrations 24 and 25. After restart, both active games resumed, rejected stale actions, rewound to old decisions and continued. Active Adaptive switched to Medium. The completed game kept its original difficulty. Exported replays preserved the old views across another restart.
- Read-only checks of the local games before and after yielded one unchanged history, 81 with refreshed move keys and zero blocked. The standalone database already has a computed summary column and can keep using it. The migration ledger now checks one checksum for migration 25. The prototype ledger entry and unpinned historical development games have no published compatibility guarantee.
- The rehearsal used loopback, one database role and shared dependencies. Production roles, images and live media delivery still need the release pipeline. See [rollback](REPLAY.md#rollback) before switching to an older release.

### Rendering and layout

Temporary counters in production React builds and Chromium layout measurements compared the pending release at `33900e0e1` with the cleanup. Layout counts can vary with image delivery. The counts below measure the work of each interaction.

| Interaction | Before | After |
| --- | ---: | ---: |
| Workshop, type five characters in a deck name | 370 identity tile renders | 0 |
| Workshop, change identity | 74 tiles | 2 |
| Library, check one deck | 20 rows | 1 |
| Skirmish, toggle one of 12 Reboot results 40 times | 480 searches and 480 previews | 0 searches and 40 previews |
| Naming a card, load 36 to 360 results | 1,944 tiles and 67 layouts | 324 tiles and 9 layouts |
| Inspect and dismiss at 360 results | 720 tiles | 0 |
| Quick Archives, expand two copies at 1440 × 900 | Control moved 30 px | 0 px |
| Card art, open and close one picker in a 196-row gallery | 785 preference reads | 1 |

Changing a Corp quantity below the first page kept all 48 loaded cards and the same scroll position. Delaying a full-size print at 390 × 844 kept the 329 × 460 zoom area in place. The thumbnail appeared once and sharpened without a second reveal. Search fields and rules agreed for all 2,689 designs in 13 languages and both naming modes.

### Responsive checks

Used [all 80 profiles](#responsive-ui-checks) in Chromium and WebKit, including short landscapes, every Duo layout, segmented displays, safe areas and mixed input. Each walkthrough used emulation. Physical devices and screen readers remain untested.

- **Workshop and library** · Three guest walkthroughs covered searching, selecting and inspecting identities, expanding results, editing quantities and Alliance influence, sorting, paging with focus and cross-page selections, label edits, archiving, undo, restore and rename. Switched into Reboot and changed languages with filters active. Checkmarks animated in place, with both motion preferences respected. Five Chromium timeouts passed on retry. Some local sockets were blocked in the guest walkthrough, which used guest storage.
- **Skirmish and rooms** · Signed-in test accounts on a local server exercised both seats, historical and current rules, eligible and ineligible pages, keyboard and touch selection, blocked reasons, guides, creating a room, changing decks and opening the editor and import menus. Rotated with a result open in 60 profiles. Six timeouts passed in isolation. Scrolled past the horizontal seam to reach the AI heading. In Chromium, expanding a preview required one layout and opening the rules menu required three. Neither caused further layouts or renders during the next 350 ms.
- **Table** · Walked naming, inspection, repeated copies, Quick Archives, manual selection and numbered sources in Table fixtures with captured commands. Also checked shortcut hints, arrow keys, tap targets, German and reduced motion on desktop and short landscape. A timed-out image proxy check passed using local static assets.
- **Card art** · Checked the gallery and inspector in English and one rotating translation on every profile, including all numbered copies, both identity faces, pinning and canceling, focus return and wrapping. This fixture used synthetic preferences and delayed images. Separately tapped real prints in both browsers on three phone and foldable sizes. Verified the thumbnail transition and reduced motion.
- **Language and log clock** · Two local seats kept an install pending through language and clock changes, reopening Settings and 60 rotations or folds. Checked art, translated rules, an ambiguous Catalan title, return to English, unchanged socket, URL and revision, then the accepted install. Both browsers retried a failed download and ignored a late response at 390 × 844 and 568 × 320. The preview and isolated release had the same locale packs. Compared every translated template and both versions of every localized card with the source translator. In Chromium at 390 × 844, switching the clock and starting a delayed French download each refreshed zero of the 99 board subscriptions to the language context, down from 99. All 99 refreshed when French was ready.

### Game logs and private information

- The Corp and omniscient view receive an ice subtype change on rez when both values were visible. The Runner and spectators see the new type without the old hidden value. The [stat test](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/engine/cardStats.test.ts) checks the source of the change as well.
- A central access uses the public access slot for contests. The [projection test](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/server/spectatorProjection.test.ts) checks both HQ and R&D, a save between bids, the public result and the absence of trackable hidden copy IDs. All three games that exposed the issue passed on the original seeds.
- Scored agendas identify the copy funding a payout. The [credit audit](tests/audit/creditAudit.ts) reconciles both identities and both score areas. [Regression tests](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/engine/gainAudit.test.ts) cover transfers, reserve debits, refills and missing entries.

The combined checkout’s `npm run audit:log` covered 230 games, 56,570 decisions, 226,280 projections and all 31 event types. The [card audit](CARD_AUDIT.md#how-to-verify-a-result) checked 4,576 rules, 2,747 answer mutations and 178,722 actions across 2,635 original and Reboot designs. The broader menu checks include all 50 amount policies. Reboot-specific questions have gameplay and recovery tests. The mutation tables cover the original 2,014 designs.

### Release verification

- The production build, `npm run check` and the append-only catalog check passed. All 747 server and media tests passed on local PostgreSQL with the gameplay audit enabled. The restarted local game served the built browser script and all 12 translation packs, and Chrome reconnected.
- The [paired cold loads](COLD_LOAD.md#release-cleanup-since-build-268) used the same source revision to isolate browser changes. The combined checkout includes the separate AI update at `825164f3e`.
- Simulated publication using build 268’s published IDs in temporary PostgreSQL tables. The next build claimed 40 pending IDs and displayed 14 bullets under **Highlights**, including both **Preparing to steal** bullets. Restarting and rolling back the catalog left the earlier history unchanged and did not repeat the notes.
- The 70 offline deployment tests passed. The local manifest covers 78,976 paths and 78,559 distinct media objects. The release runner still needs to confirm that inventory and the production image.

## What’s new after build 268 · December 20, 2026

- **Publication** · The running game and release history both showed build 268 at `11c045eef`. In temporary local PostgreSQL tables seeded with the published IDs, the next build recorded all 38 pending IDs and their replacement. It showed the 12 bullets under **Eternal and Reboot** once. Restarting preserved the entry, rolling back the catalog produced no repeat highlights and the earlier notes stayed unchanged.
- **Reading the notes** · On a clean build with the changelog changes, the local preview passed all 80 [responsive profiles](#responsive-ui-checks) in Chromium and WebKit, including short landscape phones and every iPhone Duo layout. Checked opening, scrolling to the last bullet, closing and reopening, keyboard dismissal, text wrapping and 60 rotations or fold transitions. Both browsers covered English and sampled all 12 translations. These checks used emulated guest sessions. Physical devices, screen readers and native-speaker review were outside this pass.

## Creating the same label offline · December 20, 2026

- **Responsive controls** · Ran the guest workshop, label manager and match picker in all 80 [profiles](#responsive-ui-checks), including short landscape and every Duo layout. All 45 Chromium and 35 WebKit cases passed, including samples of all 12 translations. Also checked mixed assignment at 390 × 844 and 568 × 320, and two-tab updates and reload at 390 × 844. Storage tracing found no access to the old preference keys. The full sweep used an unminified bundle and browser emulation. Physical devices and screen readers were untested.
- **Account sync** · Disconnected two signed-in WebKit sessions using a disposable PostgreSQL database. Created equivalent names on different decks with different colors and tried both reconnection orders. Both sessions and the database showed one ID with both memberships and the first accepted spelling and color. Checked global deletion and recreation in both orders, a creation that had never seen the other device’s edits, reuse of a name after renaming and a dialog left open during deletion. All eight cases passed on the source and minified builds. The server acknowledged all 23 saves on the minified build.
- **Regression coverage** · [Profile tests](tests/ui/profile.test.ts) cover concurrent creation on the same or different decks, repeated deletion and recreation, delayed assignments, competing renames and retiring an ID absent from the other device’s baseline. [Assignment tests](tests/ui/deckLabels.test.ts) check that a staged edit never changes targets when another label takes its name. Preferences use only the ID-based format. The older migration checks below describe an undeployed version.

## Offline label edits · December 20, 2026

- **Responsive controls** · The guest walkthrough passed all 80 [responsive profiles](#responsive-ui-checks), including every Duo layout, in Chromium and WebKit. Checked the workshop, label manager and Skirmish filters through migration, rename, color changes, deletion and name reuse. Sampled all 12 translations and checked mixed assignments in portrait and short landscape. The full sweep used a source bundle and emulated browsers. Physical devices and screen readers were untested.
- **Accounts** · Used two signed-in WebKit sessions with a disposable PostgreSQL database and live connections. Disconnected each browser in turn while one assigned an existing label and the other renamed and recolored it, deleted it, or deleted it and reused its name. All six revision conflicts resolved automatically after reconnection. Verified both interfaces and the stored profile, including an unrelated favorite. Repeated the three edits while the assignment dialog was open, then restored a pending backup from the old name-based format. All ten checks passed on both the source and minified builds. All 33 successful writes on the minified build acknowledged the preference data.
- **Guest tabs** · In touch Chromium and WebKit at 390 × 844, checked staged assignment and removal, simultaneous color and name edits, deletion during confirmation and equivalent spellings during creation. A Skirmish filter followed a rename and cleared when the label was deleted. Reusing the name left the new filter unselected. Two guest tabs on the minified build also confirmed that a successful save retires legacy storage and IDs survive reload.
- **Regression coverage** · [Profile sync](tests/ui/profile.test.ts) exercises both merge orders, a lost acknowledgment, reuse of a deleted name, Unicode spelling changes and concurrent assignment after the last deck was unassigned. [Server validation](tests/server/historicalDecks.test.ts) checks migration, stale writes and invalid references. [Guest storage](tests/ui/accountStorage.test.ts) checks migration and signup. [Assignment](tests/ui/deckLabels.test.ts) and [filter](tests/ui/deckFilters.test.ts) checks cover changes made while controls are open.

## Editing labels and favorites · December 20, 2026

- **Library** · Checked the label manager with and without motion across all 80 [responsive profiles](#responsive-ui-checks) in Chromium and WebKit, including short landscape phones, every Duo window and mixed input. Sampled all 12 translations. Checked search, keyboard navigation, selected filters after rename, an archive-only label, deletion confirmation and the resulting Skirmish filter colors. Four Chromium timeouts passed on isolated retries.
- **Match picker** · In all 80 profiles on the minified build, opened an English deck without a plan, one with a written plan and a Reboot preset with linked strategy text. The first showed only the identity ability in its details. Checked inspection links, expansion after resize and horizontal fit. These browser checks used emulation. Physical devices and screen readers were untested.
- **Private preferences** · The [profile checks](tests/ui/profile.test.ts) cover shared colors, Unicode names, archived decks, case changes, collisions and merging edits from two devices. In a signed-in Chromium session with PostgreSQL, renamed and recolored a label on nine decks, reloaded, deleted a different label and checked the deck bodies. A second browser saw the new color in Skirmish. Neither the public player card nor the exported decklist exposed the labels. This name-based version allowed offline devices to reintroduce old names. See the subsequent offline checks above.
- **Workshop** · Opened the identity editor and guide, starred the deck, saved labels and confirmed the header controls fit and responded across all 80 profiles. Checked all 12 translations on a sample of screen sizes, including new drafts and saved decks with unsaved edits. In signed-in WebKit at 390 × 844 and 1440 × 900, saved labels on a preset copy and a conflicting draft without changing the original. Inspected the mobile header with a long title. The name and identity open the same editor. Guided presets have a separate text link and the label controls span the panel below.
- **Motion** · Profiled 48 interactions in a warm Chromium guest session at 390 × 844 with two matching decks. Stars and assignment checkboxes needed no layout. Swatches and filter chips needed one layout each, with none at the end of the transition. React committed once per control change or twice per filter change and did no work on the intervening frames. Dialog transitions occasionally incurred one or two extra layouts. Median dismissal took 146 ms with motion and 4 ms with reduced motion. Both the system and application settings suppressed the animations. A 543 ms frame gap under host load did not recur in the repeat run. These timings come from a Mac with an emulated viewport.

## Organizing the deck library · December 20, 2026

- Checked the library, Skirmish picker, [deck pagination](tests/audit/deckPages.mjs) and Reboot format controls across all 80 [responsive profiles](#responsive-ui-checks) in Chromium and WebKit. This includes every Duo size, short landscape phones, hinges, safe areas and mixed input. Three Chromium timeouts passed on isolated reruns. Sampled the translated editor and picker in all 12 languages. Checked the revised phone heading in all 12 at 320 × 568.
- Selected across pages and searches, cycled mixed memberships, created labels, saved and canceled, rotated during editing, and filtered by several labels, source, faction, side and format. Checked sorting, stars, guides, ineligible decks, unchanged selections after filtering and archiving, undo and restore. Tried 12 long labels in portrait and landscape. Current and pinned Reboot rules identify the pool without an empty list field. Open Standard retains that field.
- Checked signed-in room selection and workshop import, and guest Skirmish selection for both seats and match start, at 390 × 844 and 1440 × 900 in WebKit on a disposable database. Only player choices updated Recent. Focused tests cover private storage, validation, signup, sync, deletion, bulk editing, filtering, archive behavior and edition names.
- The layout checks used local source bundles and browser emulation. Some picker runs blocked image requests. Screenshots used the actual thumbnails. The no-playable-decks case used a fixture. Physical devices, screen readers and production account sync were outside this check.

## Sharing Reboot decks · December 20, 2026

- Compared all 971 English titles to the [RetekiDB catalog](https://nrdb.reteki.fun/api/2.0/public/cards) and imported each in all 13 interface languages. All 25 published links returned the expected identity and quantities. In Chromium, imported [HB Fast Advance](https://nrdb.reteki.fun/en/decklist/15/-preconstructed-hb-fast-advance) from the live public API without credentials or a referrer.
- Ran the public site's [importer](https://nrdb.reteki.fun/js/directimport.js), [name matcher](https://nrdb.reteki.fun/js/nrdb.fuzzy_search.js) and [clipboard exporters](https://nrdb.reteki.fun/js/nrdb.js) locally with the public card data. All 25 outbound lists matched the expected codes and quantities. The importer ignored the standalone format line. Its first choice matched for all 971 cards, with alternatives for 23 names. Inbound plain text, Markdown and BBCode passed with all four groupings for all 25 decks after accounting for the pack heading The Source. No external account or save was used.
- Checked import and export in Chromium and WebKit across all 80 [responsive profiles](#responsive-ui-checks), including short landscape phones, all iPhone Duo layouts and 60 rotations. Checked text, files, published links, copy failure and success, mixed drafts, missing links and samples in all 12 translations. Used recorded API responses for the layout matrix. Also checked wrong-side rejection and fixed room rules on desktop and short landscape. Clipboard responses were simulated. Physical devices, on-screen keyboards and screen readers remain untested.

## Reboot names and All decks · December 20, 2026

- Opened both Skirmish shortcuts with and without a saved deck, changed sides, selected an AI deck and inspected a linked guide card across all 80 profiles, with 60 rotations and samples in the 12 translations. All decks included the save. Reboot preconstructed offered just the 12 Runner or 13 Corp community lists. A workshop draft with both Jackson Howard designs showed their different trash costs and switched labels with the format. Repeated a timed-out scroll successfully.
- Compared 13,104 localized SVGs for 501 patches and three reverse faces at both sizes. Only the title and accessible name changed. The [language](tests/ui/language.test.ts) and [deck import](tests/rebootLegality.test.ts) checks cover distinct card references, translated title collisions, reverse faces, short identity names and explicit FFG imports.
- Played and replayed Reboot positions in Chromium and WebKit across all 80 [responsive profiles](#responsive-ui-checks), including every iPhone Duo layout and short landscape phones. Checked identity inspection, a patched installation, compact and detailed logs, and jumping to a move in replay. Sampled German on phone and desktop and confirmed that a mixed-format match kept its edition label. Physical devices and screen readers remain untested.

## Retiring the four Trace Seven Reboot presets · December 19, 2026

- Both Skirmish seats, both multiplayer roles and the workshop showed the 12 Runner and 13 Corp community decks across all 80 [responsive profiles](#responsive-ui-checks), including short landscape phones and every iPhone Duo layout. Checked guide inspection, personal copies of drafts from all four former presets, saved deck selection and the All decks shortcut, plus 60 rotations and samples in the 12 translations. Repeated checks with separate temporary servers after hitting a connection limit and corrected a readiness check in the walkthrough. On the 933 × 392 landscape layout, scroll after switching roles to bring Choose deck above the bottom inset. Physical devices and screen readers remain untested.
- Using a temporary database and real WebSocket connections, started one Skirmish against each former opponent on the earlier build. After restarting on the new build, resumed each game, kept the opening hand, played to the next decision, conceded and rematched. Both decklists matched exactly on resuming and rematching all four games.
- The [offline benchmark](AI-archive.md#paired-hard-matches) still includes its 29 original lists and 210 pairings. Its documented Smear Campaign score reproduced on turn 14 with four credits remaining. The full tournament was not repeated.

## Reboot deck guides · December 19, 2026

- Opened the [25 published guides](REBOOT.md#preconstructed-decks) on desktop. Checked each byline and source URL on RetekiDB. All 70 card references across the game plans and tips matched their Reboot designs, including cards in the opposing deck and Adam’s starting directive. The [guide check](tests/ui/deckGuides.test.ts) also covers a translation that reverses two links.
- Both Skirmish seats, the deck browser and the workshop passed across all 80 [responsive profiles](#responsive-ui-checks) in Chromium and WebKit, including every iPhone Duo layout and short landscape phones. We checked the collection filters, game plan, full guide, source link, card inspection and return, rotation, editing a copy and existing sparring advice. Sampled the translated labels, plans and tips in all 12 additional languages. Two Chromium profiles timed out in parallel and passed individually (594 × 368 in French and 1114 × 720 with a vertical hinge). Physical devices, screen readers and native-language review remain untested.

## Reboot preconstructed decks · December 19, 2026

- All 12 Runner and 13 Corp lists matched the [community exports](REBOOT.md#preconstructed-decks), including identities and individual copy counts. All passed Reboot legality. The [Skirmish checks](tests/ui/practiceRules.test.ts) cover both seats, switching formats by faction, and keeping saved decks and explicit workshop choices.
- Medium bots finished all 156 pairings with one seed per pair. They made 32,076 legal moves. All 1,113 JSON restores preserved the available action keys. This checks that the decks can play through a match. It does not measure how well the AI pilots each list.
- Skirmish and the workshop passed on all 80 [responsive profiles](#responsive-ui-checks) in Chromium and WebKit, including short landscape phones and every iPhone Duo layout. Used a live local match server and guest accounts. Checked each seat’s lists, deck details, search, pagination, card inspection, switching sides and formats, examples and saved decks, editing a copy, testing a workshop deck and starting a match. Rotated or unfolded 60 layouts with the picker open. Sampled the collection labels and complexity rating in all 12 translations. Eleven Chromium profiles needed individual reruns after ten automation timeouts and one early safe-area check. Physical devices, screen readers and native-language review remain untested.
- Median time from clicking to adding the first deck row to the DOM was 9 ms across 45 Chromium profiles and 18 ms across 35 WebKit profiles. Subsequent openings took 5 ms and 12 ms respectively. These timings exclude painting and image downloads.

## Choosing a group of effects · December 19, 2026

- Psychomagnetic Pulse passed in Chromium and WebKit across the 80 [responsive profiles](#responsive-ui-checks), including every iPhone Duo and short landscape layout, with additional samples in the 12 translations. Tapping a heading, an effect or blank space chose the whole column. Both labels and their effects stayed in printed order after the Corp exchanged A and B. Checked inspection, rotation, both empty-group states, no installed program, accessible button names and keyboard selection.
- Each Corp transfer animates the tile faces for 210 ms. The Runner’s two columns appear together over 180 ms. Rapid input and rotation interrupted transfers safely. Both system and in-game reduced motion suppressed the animations. On a 390 × 844 phone, the editor kept its height across all valid splits. At 951 × 585 with a vertical fold, one check caught the disabled confirmation moving below the viewport during a rapid transfer into an empty group. We repeated the check after motion settled. Short panels can scroll. Physical devices and screen readers remain untested.
- On a populated 390 × 844 board in Chromium 149 with 4× CPU slowdown, each of 12 valid-to-valid transfers took one browser layout and one React commit. Neither repeated during the following 300 ms. The 12 transfers into or out of the four-effect column took three layouts and one commit each. Median handling time across the 24 synthetic clicks was 8.4 ms. With the rest of the board’s motion enabled, eight Runner prompts used a median of six layouts and four commits across the entire board. Disabling just the columns’ animation gave the same counts. All ten immediate Runner taps sent one command during the animation. Across both seats there were no tasks of 50 ms or longer. A few frames during the handoff and immediate choice took up to 40 ms. These measurements exclude network latency.
- Two players on real WebSockets resumed pre-editor saves paused at either decision. The offered keys matched, the group labels survived a server restart and only the Corp could exchange them. All 28 restored outcomes passed in the [rules tests](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/engine/rebootCorpAgendas.test.ts).

## Smaller historical image references · December 19, 2026

Compared with `fd1432486`, the first historical thumbnail and enlargement used the same 307 redirect and 200 image response while the English URL list was held back. New lookups after download went directly to the fingerprinted images. Cold English and French Standard hands each decoded five cards and accepted the first move without requesting other languages or historical packs. See the [bundle sizes and serving paths](SERVING.md#what-a-translated-game-downloads).

The compiled browser resolver returned the expected thumbnail and HD targets for all 30,040 historical pairs across 13 languages with cold, loaded and failed lists. All 2,718 workshop face keys were distinct. The 137 older portrait fronts and 36 workshop scans kept their direct URLs. The language and art JSON files and the media manifest were byte-identical to the baseline.

Workshop and pinned replay checks passed across the 80 [responsive layouts](#responsive-ui-checks) in Chromium and WebKit, including all iPhone Duo layouts and short landscape phones. We inspected both Caterpillar faces in English and one of the 12 translations per layout, turned the screen or unfolded the cover during zoom, and checked Mandatory Upgrades and all four Jinteki Biotech faces in English. Two Chromium fold profiles (720 × 1114 and 951 × 585) timed out tapping The Tank after the image decoded. Both passed twice in isolation. The replay checks passed on the first run. The CDN was simulated locally and the WebKit harness followed the verified redirect target. We compared request chains without measuring live CDN latency. Physical devices and screen readers remain untested.

## Historical card image downloads · December 19, 2026

Forced the optional historical image list to return HTTP 503. Workshop and replay checks passed on all 80 [responsive layouts](#responsive-ui-checks) in Chromium and WebKit, including every iPhone Duo and short landscape layout. Each workshop used English and one of the 12 translations. We checked one failed download per language, selecting a printing, thumbnails, full-size previews, and rotation or unfolding on the 60 ordinary touch layouts. Both pinned identities kept their artwork when opening and advancing an English replay.

On a 568 × 320 Chromium touch screen, a failed initial French language download left English usable. Settings retry restored French. A stalled and then failed French historical image list still allowed inspection. German loaded independently. After advancing the clock 61 seconds, another French lookup retried successfully and used fingerprinted URLs directly. Separate cold Standard matches in English and French each decoded all five opening cards in the selected language and accepted Keep without downloading historical packs.

The checks used the [SQLite redirect handler](SERVING.md) and a local stand-in for the CDN. Chromium followed redirects. The WebKit test client followed the returned Location on its behalf. Physical devices, screen readers and the live CDN were outside these checks.

## Splitting effects on the board · December 19, 2026

- Used Psychomagnetic Pulse in both seats across the 80 [responsive profiles](#responsive-ui-checks) in Chromium and WebKit, including short landscape phones and all iPhone Duo layouts. Repeated the walkthrough in each of the 12 translations. Both columns stayed side by side. Effect buttons were at least 44 CSS pixels high. Inspecting the source and rotating the 60 ordinary touch layouts preserved the draft.
- Checked all 16 assignments with a keyboard on desktop. Focus followed the moved effect. An empty group blocked confirmation. Each valid assignment sent one existing key on confirmation. The Runner saw the same labels and could choose either group. The 390 × 844 phone showed the whole prompt for a 2–2 or 1–3 split. Short landscape layouts can scroll, and some long words wrap. Physical devices, screen readers and native-speaker review remain untested.
- [Rules tests](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/engine/rebootCorpAgendas.test.ts) restored all 28 paths through the seven original offers, both A/B assignments and either Runner answer. A separate two-player WebSocket check reopened a pre-editor save in a disposable database. The wrong seat could not answer. The Corp’s reversed labels survived in history and in the Runner’s decision after a server restart. The Runner chose core damage and kept the installed program.

## Reboot match decisions · December 19, 2026

We restored a sample of each of the 87 registered Reboot decision types and checked how the shared board would present it. We found 50 card picks, two card-name searches, seven server choices, one amount picker and 27 button menus. The controls can change with the legal options and the space available.

We drove nine [Reboot prompts](REBOOT.md#in-game-choices) from real engine positions through the table on all 80 [responsive profiles](#responsive-ui-checks) in Chromium and WebKit. This included all iPhone Duo layouts, short landscape phones, safe areas and 12 additional translated cases per prompt. All 828 cases passed. We checked board targets, inspection, revising and confirming a five-card selection, both players' effect and price choices, and the keys sent by the controls. The price and the selection survived rotation on the 60 ordinary touch profiles. A separate 320 × 568 check showed the empty program target without disabling the split.

The browser walkthrough captured commands locally. Gameplay and frozen recovery tests exercised resolution, reopening a partial selection and keeping private choices hidden. Live multiplayer delivery, physical devices, screen readers and native-language review were outside the walkthrough.

## Published Reboot card faces · December 19, 2026

The workshop and inspector passed in Chromium and WebKit across all 80 [responsive layouts](#responsive-ui-checks), including short landscape phones, simulated safe areas and every iPhone Duo layout. We checked Account Siphon, Caterpillar and Project Genesis, including all seven faces, zoom and artist credits. Extra runs covered all 12 translations and separately numbered reverses in the catalog. Two Chromium image decodes failed and two deck imports timed out on a shared test server. All four passed individually and in a full Chromium run with isolated servers.

An offline comparison covered all 8,489 pairs of board and inspector images across 13 languages, including the existing placeholder for Rasmin Bridger. The 14 separately numbered reverses matched their inspector faces. All other formats kept their previous print records. The build, localization checks and nine media delivery tests passed. Browser checks sampled the artwork. Physical devices, screen readers and native-language review were outside this check.

## Public Netrunner guides · December 19, 2026

Checked all three guides across the 80 [responsive layouts](#responsive-ui-checks) in Chromium and WebKit. Rotated through English and all 12 translations using browser and saved language preferences. The headings, tips, page titles and descriptions matched the requested language. Every line and both links were reachable, with scrolling where needed. We repeated the four safe-area cases after a second screenshot session cleared the simulated insets. All passed. Both browsers also showed the complete English pages and working links with JavaScript disabled on desktop and phone.

Followed the wordmark and action links and went Back on each layout. On a 390 × 844 phone we also loaded the connected menu, lessons, Skirmish and multiplayer sign-in with a simulated guest and lobby. Other layouts checked the destination HTML. Separate Chromium walkthroughs reached the first move in a guest Skirmish and a private Standard match with two disposable sessions. Physical devices, screen readers and live search indexing were untested.

The guides needed no game bundle, language pack, account or socket. Their combined script and stylesheet fell from 203 to 17.2 KiB gzip, excluding HTML, fonts and art. The 12 game language packs were unchanged. The local server still advertised the same four canonical URLs and returned `noindex` for the 12 private routes checked.

## Reboot through New Normal · December 19, 2026

- An English walkthrough passed all 80 [responsive profiles](#responsive-ui-checks) in Chromium and WebKit, including short landscape, every iPhone Duo layout, hinges, safe areas and mixed input. It covered workshop rules, identity selection, imports, exports, collaboration searches and card inspection. In Skirmish it covered pinning the edition and playing a preset. In multiplayer it covered room creation and deck selection. After integrating the shared title changes, we repeated the walkthrough at 320 × 568, 568 × 320 and 594 × 368.
- In both browsers, the Reboot menu, format details, rules and artwork for patched and new agendas passed in the 12 other languages at 320 × 568 and after rotation to 568 × 320. All 8,489 thumbnail and zoom pairs agreed on their labels, including reverse faces.
- A disposable two-player room rejected an original FFG identity, accepted two Reboot decks and preserved both seats’ format through the opening choices. See the [pool and gameplay checks](REBOOT.md#card-faces-and-play-checks).
- The walkthroughs used emulated input and screen sizes. Physical devices, screen readers and native-speaker review remain untested. The language walkthrough sampled designs and layouts. The export check did not inspect the system clipboard.

## Shared translated card names · December 19, 2026

- Compared 2,054 workshop designs and their 11 reverse faces across all 13 languages. The [regular language check](tests/checkLanguages.ts) compares the table, named references, workshop and structured log, checks compact qualifiers and verifies search spellings. [Interface checks](tests/checkInterface.ts) reject raw titles and unqualified spellings in rendered labels. TypeScript requires resolved names in translated log entries. Temporary probes rejected 18 bypasses and accepted nine legitimate uses.
- In Chromium and WebKit, checked the action panel, match log and workshop across 1,040 combinations of all 80 [responsive profiles](#responsive-ui-checks) and 13 languages. Tested long names, source and log inspection, search, an encounter with strength and cost, deck lists, gallery, import and export. Tested the two French Earth Station faces at five sizes in both engines. Inspection sent no game action. The breaker sent the original key.
- All 178 qualified front names matched the intended design in workshop search and import. Checked raw names with printing codes, displayed names, English exports and conflicting suffixes. When a translation is another card’s English name, the bare title retains its English meaning. A matching code or qualified name selects the translation.
- In a disposable match, the Corp named Pipeline from the two Spanish “Conducto” results. Both the desktop Corp and the mobile Runner saw the same reminder and could find and inspect Pipeline in the log by either name or the combined label.
- All 24,780 card face labels in the 12 translated browser packs matched the full language catalogs before historical rules text loaded.
- [Compiler checks](tests/ui/cardLabels.types.ts) require a public reference or a resolved title in card UI. Negative cases cover a plain string returned by a helper, formatted prose, spelling keys, an override without a seat projection, the card slot in translated sentences, accessible image labels, actions, the log and the workshop. TypeScript fails if a slot is widened to accept one of these. The [source check](tests/ui/interfaceSlots.test.ts) rejects unclassified reads of catalog and projected titles before helpers return them. Native HTML still accepts arbitrary text. These checks cannot identify card names in arbitrary runtime data.
- Repeated the 80-profile, 13-language checks for the typed action panel and log, incoming damage, workshop, deck previews and lobby identities. The damage banner linked to a physical copy only for the seat that could identify it. Checked prepared responses, triggers and replacement confirmations in both engines at five sizes in every language. Dispatch kept its original key. Both card names appeared in the replacement prompt.
- Checked Heist and puzzle card controls in 2,080 Chromium cases covering both hand preferences across the same profiles and languages. All 377 comparisons of Heist names matched the previous wording. In another 8,320 tracker checks, both agenda and upgrade prizes showed the correct name before and after the Runner took them. Checked the preview target, bounds and briefing callback with simulated clicks. These component checks exercised selection and inspection. They did not include complete campaign, Heist, puzzle or achievement playthroughs.
- The broad browser checks used engine projections, sample log entries, placeholder art and programmatic activation. Separate touch, mouse and keyboard checks used localized art. The resolver changes preserved all 53,987 hashes in the media manifest. Physical devices, native software keyboards and screen readers were outside this check.

## Naming cards · December 19, 2026

- Exercised all six naming effects with live engine offers in Chromium and WebKit across 13 languages and all 80 [responsive configurations](#responsive-ui-checks). All 6,240 picker cases passed, including short landscape, Duo, square, mixed input, safe areas and hinges. Checked focus, counts, grouping, search, stable search position and submitting the original action key. Checked lone and paired results, including a pair split across two groups.
- In disposable two-player games, tested desktop and touch search, progressive scrolling, clearing an empty result, inspection, View board, reopening and committing. The opponent received no private question or suggestions. An Unlimited menu of 2,014 titles rendered 36 initially. With one result on a 390 × 844 phone, the dialog measured 316 CSS pixels high, down from 680.
- All 12 translated languages had designs sharing a name. Verified distinct labels across 2,018 designs in every language. The [regular language check](tests/checkLanguages.ts) requires exact matches for the displayed, translated and English names and any alias. In Spanish, both Conducto designs preceded a partial match. Both seats saw the chosen design on the board. Japanese and English searches found the same card in a Japanese match.
- The board reminder passed 1,040 layout and language combinations with the longest local title, another active choice, and a run in progress. Tested opening the list, inspecting the named design and returning. The broad layout checks used placeholder images. Separate matches and screenshots used real artwork. Physical devices, native on-screen keyboards and screen readers were outside this check.
- Verified unchanged action keys, saving and reopening a choice, replay compatibility, and the separate choice of physical copies after naming. Suggestions use the perspective’s visible cards and recent events. Older reveals can leave that window. Unstructured legacy reminders keep their existing text.
- The production build, `npm run check` and 1,144 focused tests passed in an isolated checkout. Reran the multiplayer tests after the build supplied their required media manifest. Rebuilt the local client and repeated the two-player Spanish and English cases after routing the English qualifier through the shared title resolver.

## Historical Skirmish presets · December 19, 2026

- Verified 25 NetrunnerDB publication IDs, sides, identities and card counts against the AI tour archive and the published lists. The [rotation and list manifest](data/formatHistory.py) passed its archive check. Nine tournament pairs cover the 36 previously empty Standard editions, including 14 without a list. Beyoken’s seven decks pass all 39 Eternal editions.
- The Skirmish regression made 386 successful starts on disposable PostgreSQL schemas. It used the browser’s initial selection, side swap and submission without saved decks, then checked the stored seats and editions. Included 136 Standard editions, 15 Startup, 39 Eternal, two teaching games and each deck’s own rules.
- Sampled 12 deals on Medium and 12 on Hard for each suggested Standard matchup with the local AI during development. All 216 games finished and both sides won games in every pairing. All 12 Eternal matchups finished two deals each on Medium. Small self-play samples helped choose the Standard pairings. They do not measure human balance.
- In Chromium and WebKit, empty guests passed all 80 [responsive layouts](#responsive-ui-checks), including short landscape phones, iPhone Duo cover and inner screens, hinges and mixed input. Tested four Standard pools, both deck groups and seats, list inspection, selection, all seven Eternal faction buttons, seat swaps and match starts as Corp in Standard and Runner in Eternal. Also checked workshop search, loading and Test. Signed-in German accounts passed at 320 × 568 and 568 × 320 in both engines.
- Measured visible titles separately from their larger touch targets. Stacked folds could scroll controls clear of the hinge. Retried timeouts and interrupted server starts during concurrent edits. Four Chromium workshop cases ran separately from Skirmish. Physical devices, screen readers and full games in the browser were outside this check.
- Repeated all 80 layouts and the German signed-in cases after consolidating Eternal under **Faction sparring**. Both modern shortcuts preserved the chosen factions on entering Eternal. Checked the single shortcut, both seat browsers, workshop search for Beyoken, returning to Standard and starting on either side. One Chromium Duo cover timed out and passed on retry.
- Verified the production build, 61 focused tests and `npm run check` on an isolated copy of the committed source plus the preset changes. This included Docker packaging and all 12 language packs.

## Runner facedown cards · December 19, 2026

Apex's owner can distinguish a facedown copy from an active copy. Tested the projected boards and payment choices with real engine commands in headless Chromium and WebKit at 80 responsive configurations. These included short landscape phones and each iPhone Duo cover, inner and return layout, including hinged layouts. Checked English and German, an 18-card picker, and payments for Endless Hunger, Heartbeat and Prey. The live same-name breaker remained active. The Corp view continued to hide facedown identities. Checked 24 additional German placements. Physical devices, screen readers and live multiplayer were outside this check.

## Format dropdown · December 19, 2026

- In Chromium and WebKit, exercised the shared dropdown across 80 [browser configurations](#responsive-ui-checks) × 13 languages (1,040 cases). Covered new rooms, workshop creation, imports, edits to historical and original boxed decks, and Skirmish. Checked option hit targets, safe-area bounds, active choices and keyboard focus. The menu stayed on one pane in all 52 folded cases. Long original deck format labels may wrap. None of the three current format names broke across lines.
- Checked click, tap, arrows, Home, End, Escape, Tab, outside dismissal, return focus, rotation and the Other rules dialog. The matrix simulated room creation and match replies. Device emulation leaves physical folds, platform select sheets and screen readers untested.
- Also used the built app with PostgreSQL in desktop Chromium and phone WebKit. Checked all current formats, cancelled and applied per-deck rules, returned from each seat's workshop, launched a historical match, rematched with the same edition and recovered the previous preference after testing a deck. Escape left the parent editor open.
- Rechecked the final menu width in 351 combinations. Tested pointer or touch on all three surfaces across 80 configurations, rotating languages. Four Chromium input runs timed out and passed on retry with images omitted.

## One format menu · December 19, 2026

- Checked rooms and the workshop, then Skirmish, in Chromium and WebKit across all 80 [responsive configurations](#responsive-ui-checks) and 13 languages. Each sweep covered 1,040 combinations. Rechecked 182 narrow and landscape menus after adjusting Japanese wrapping, 221 narrow and hinged Skirmish cases after fixing French and Russian overflow, and both stacked folds in all 13 languages after moving controls clear of the seam.
- Exercised keyboard focus, Escape, touch, pending draft cancellation, guest recall, imports, presets, original boxed decks, current, pinned and per-deck choices. Checked workshop return for both seats in 20 additional combinations. The full sweeps used simulated room and match responses. Physical devices, system select sheets and screen readers remain untested.
- With real PostgreSQL and the built app in desktop Chromium and phone WebKit, checked both seat imports, Back, the untouched standalone draft, match start, reload, concession and rematch. Both decks kept Terminal Directive and MWL 1.2. Verified per-deck play, teaching games and workshop tests that leave the Skirmish preference alone. A separate restart retained the edition, and the server rejected illegal decks on either side. Reloading the standalone workshop URL during a Skirmish detour loses the temporary return path. The seat draft is still available on reopening that seat and edition.
- Repeated all 1,040 Skirmish cases after moving deck selection onto the name, with separate identity inspection. Included both sparring sets, factions, detailed plans, guides and skill choices. Checked keyboard, mouse or touch in ten cases, and long unbroken deck names in twenty. Repeated the PostgreSQL flows on desktop and phone.
- Checked faction button widths, label bounds and selection across another 1,040 cases after balancing narrow rows. Corp choices filled one row or two pairs. Runner choices filled one row. Across four hinge configurations, 13 languages and seven setups, no control or deck heading straddled a fold on entry. Short screens scroll above the sticky start controls.

## Tournament format choices · December 19, 2026

- Checked new decks, imports, editing old editions, preset games and room creation across all 80 [responsive configurations](#responsive-ui-checks) and 13 languages. All 1,040 combinations passed. A separate sweep of the same size checked saved deck labels, Skirmish, the room chooser and lobby listings. Repeated the shared defaults checks in 20 English and Japanese combinations and exercised keyboard, mouse and touch in ten sample cases.
- Confirmed that a remembered boxed format falls back to Standard for a new room or standalone import. An existing boxed deck can keep its original pool, and importing for an existing boxed room uses that room’s rules. All 190 tournament editions keep their IDs. At Vantage Point, No list in Standard or Eternal keeps the exact Open NSG or Unlimited pool. All 66 related tests passed.
- These browser checks used Chromium and WebKit with simulated requests, safe areas and screen segments. They covered short landscape phones and all Duo layouts. Physical devices, OS picker sheets, screen readers and live room submissions were outside this pass.
- Concurrent AI and engine edits interrupted the shared build and type check. Ran `npm run check` and the production build from the committed source plus these changes, using the existing media manifest. Both passed, with 1,399 ruling rows covered and none missing. Restarted this checkout on port 4310 and verified the served CSS and JavaScript against the build and their content hashes.

## Playable decks and the room workshop · December 19, 2026

- Exercised the shared chooser in Multiplayer and Skirmish across all 80 [responsive configurations](#responsive-ui-checks) and 13 languages. Checked playable and ineligible decks, no playable decks, empty filters, reasons, details, changed selections, AI decks and independent pagination with more than 20 decks in each list. All 1,040 combinations passed after fixing a long Russian label on short landscape screens. An English pass in all 80 configurations included the applicable keyboard, hover and touch interactions.
- Exercised the room workshop for both seats in 455 WebKit and 585 Chromium combinations. All 2,080 scenarios passed, including creating, copying, switching rooms, repairing a draft, rejection and retry. Repeated paste and local file imports with the final layout. The room workshop kept the side and edition fixed through loading, switching seats and reconnecting. Spot checks in both engines confirmed that a later ban or an earlier release cutoff could block the same list for play while still allowing edits. Simulated NetrunnerDB responses covered a failed request, missing deck, wrong side, unfinished list, seat change mid-request and successful retry.
- Tested the production app with signed seats on a disposable PostgreSQL server. Used a public room in desktop Chromium and a private room in phone WebKit, both with Revised Core and MWL 2.0. A legal import returned with the deck selected. An unfinished import survived a reload and was selectable after adding a card. Editing a copy kept the original. Verified the edition, identity and card counts on the server, no automatic ready or deal, and preservation of the separate workshop draft. Both historical deck server tests passed.
- All 33 deck and workshop search tests passed, including a new regression for another tab changing a room draft’s saved side or rules. The translation, decision, type and release history checks and the production build passed. Restarted the local server and verified both served bundles against the built files and hashes. Browser checks emulated screen segments, safe areas and input devices. Physical devices, OS file pickers, screen readers and the live NetrunnerDB service were outside this pass.

## Release pools, lists and deck selection · December 19, 2026

- Checked the [offline archive](FORMATS.md) with `python3 -B data/formatHistory.py --check`. It contains 93 release pools, 53 lists and 190 supported choices including unlisted play. Rules tests cover reprints, between-release updates, penalties, universal influence, restricted identities, subtype bans, copy limits, agenda caps and per-design points. They compare all live cards against the original Standard, Startup, Open NSG and Unlimited editions.
- Exercised workshop setup, switching and keeping an ineligible identity, editing a deck, the budget, library, import, list details and nested card inspection across all 80 [responsive configurations](#responsive-ui-checks) and all 13 languages. Checked short screens with scrolling faction choices and both experimental lists. The deck review shows the real selection. It omits a repeated identity and keeps full details expandable.
- Exercised room setup, lobby listings, deck search, eligibility, selection, profile updates, Skirmish and disabled reasons across the same 1,040 combinations. The 80 English input checks covered hover, keyboard focus, tap and Escape as applicable. These Chromium and WebKit checks used simulated requests, screen segments and safe insets. A separate two-seat test started an MWL 1.2 match on the local test server. Physical devices, OS picker sheets and screen readers remain untested.
- The preexisting frozen save fixtures and four gameplay runs with restore after every decision passed. The read-only local check reconstructed all 81 saved matches with refreshed offers and blocked none. It did not modify the saves.
- `npm run check` passed in an isolated copy of the format changes. Of the 4,562 tests discovered there, 4,554 passed. Eight asset and hosting tests rejected symbolic links to the shared media directory. All eight passed with actual checkout paths. Both new server tests ran separately against disposable PostgreSQL. Conflict captions distinguished two versions of a same-named deck.
- The shared checkout’s production build passed with 1,399 covered source rows and no missing rows. Restarted the checkout on port 4310 and matched the returned CSS and JavaScript to the new files and their content hashes. All seven asset tests passed again on those files.

## Historical rulings and saved choices · December 19, 2026

The [review](data/historicalRulings.json) covers all 541 historical NetrunnerDB entries against [Comprehensive Rules 26.03](https://rules.nullsignal.games/) and the [updated rulings](data/rulingUpdates.json). The inspector includes 504, of which 480 have NSG verification. Each has a short Trace Seven explanation, expandable questions and answers in all 12 translated languages, and the English source. Editorial corrections in the English text are identified in the inspector. No outside translation service was used. The Chinese scripts share a locally converted draft with terminology revisions. There was no independent native-language review.

- The production build ran the rules tests and linked 1,399 source rows, including all 540 nonempty historical rows. It hid 36 superseded historical entries, two superseded entries from the earlier catalog and the empty Cold Read row. The five visible exceptions discuss etiquette, art or flavor text. Linked tests check the current rule even if the archived answer was superseded. Coverage of a row does not guarantee coverage of every interaction with other cards.
- The three-worker Node suite passed all 4,553 tests with PostgreSQL and the gameplay audit. Packaging, TypeScript, progress schemas, effect delegation, languages, decision controls, campaign clips and release history passed. After separating public design naming from tile styling, repeated the build's rules suite, all 707 server tests and static checks.
- Verified the previous 1,718 frozen cases and position payloads were preserved before adding two decision samples. The [frozen comparison](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/recovery/continuation.mjs) looks up a permutation by the old decision, sorted rule identities and ice positions to check existing digests against reordered offers. Recovery exercised reordered menus, changed quotes, expired tokens, private preparations, branching, replay projections, catalog growth and old card pools. The read-only save check on the local database accepted 81 matches with refreshed offers and blocked none.
- The [inspector walkthrough](tests/audit/historicalRulings.mjs) expanded and collapsed the ruling list and original text, navigated between cards, used keyboard shortcuts and changed the language while the inspector was open. It rotated the 12 translations across all 80 [responsive configurations](#responsive-ui-checks). Repeated the full matrix after adding 6,048 expanded translations. With Mirror and DJ Fenris, both languages could be expanded together, including a long answer and a marked timing correction. The last test badge and both disclosure controls remained reachable.
- The [two-seat walkthrough](tests/audit/historicalTiming.mjs) covered a reload during Adam's setup, restricted memory and program trashing, paid and click breaks, private HQ pile selection, shuffling and agenda steals across the same 80 configurations. It used the session API for intervening moves.
- [Reversed trace, psi and steal costs](tests/audit/historicalTrace.mjs) also passed all 80 configurations. Together the three walkthroughs used Chromium and WebKit emulation, including short landscape phones, all iPhone Duo layouts, safe areas and mixed input. Board checks used English and German, with English for the trace. They covered both hands and unfolding the Duo during setup. The split-source funding editor, physical devices and screen readers were outside these walkthroughs.

### Card choices and recovery

[Reproduction commands and board selection](CARD_AUDIT.md#play-the-match-test-choices-in-a-browser) describe the link between the gameplay checks and the browser inputs. The [match driver](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/tests/matches/driver.ts) compared live and restored play for 20,155 submissions in 2,444 passing scenarios. All 2,342 tested alternate answers changed a gameplay assertion.

| Walkthrough | Browser coverage | What it checks |
| --- | --- | --- |
| [Match inputs](tests/audit/cardInputs.mjs) | 5,722 positions distributed across 80 profiles and 13 languages | One submitted key per position, ordered picks, payments, number and title searches, breaker commands and manual choices. Includes 3,271 Runner and 2,451 Corp positions. |
| [Unseen access and damage](tests/audit/decisionMatrix.mjs) | 80 profiles × 13 languages | Distinct public root names, Snare! accepted and declined, nested damage prevention accepted and declined, tag, credit, grip and heap outcomes. The other seat cannot act or see hidden targets. |
| [Archives Quick picks](tests/audit/archivesQuick.mjs) | 80 profiles × 13 languages | Select individual copies and hosting tools, remove a card, access the remainder or decline. Check that the plan stops when the available information, costs or eligibility change. |
| [Hand input](tests/audit/handTargets.mjs) | All 80 profiles with rotating languages | Tap or click a card and use the keyboard for its neighbor. At 820×1180 and 660×659, a Chromium edge tap or drag must never act on the adjacent card. Clear taps and drags still reach the intended card. |
| [Breaks and amounts](tests/audit/breakAmounts.mjs) | All 80 profiles with rotating languages | Stable e3 rows, direct payment and decline, Paperclip repricing, deliberate guesses, suggested amounts and changing language mid-edit. |
| [Nested protection](tests/audit/nestedBreaks.mjs) | Two live seats at all 80 profiles with rotating languages, plus all 13 languages at 568×320 | Copied subroutines, duplicate targets, private grip payment, declining, paying credits or sacrificing the source, and reloading with the payment pending. |
| [Resume and rewind](tests/audit/resumeOffers.mjs) | Two live seats at all 80 profiles with rotating languages | Resume an old unpaid break, reject stale keys, reprice selections, approve and decline rewinds, retain mixed payments and restore counters. Hold or fail the history request while the players answer. Open and dismiss the rewind details by hover, keyboard or tap without answering the request. |

The broad input check covers the first tested move for each of 2,977 executable effects and 2,900 answer categories, including 354 categorized as decline and 351 as no. All 2,014 constructed designs appear across the synthetic positions. A position can cover several effects. All 5,722 inputs also passed on a single English Chromium desktop. The linked walks use additional, deliberately selected branching scenarios. **Only the access and Archives walks repeat across all 1,040 profile and language pairs.** This does not enumerate every card combination.

With two Cupellations and Archives Interface installed, one confirmation passed on all three tools and accessed 12 faceup cards in sequence. In the mixed plan, the selected copies moved to the requested destinations. The Archives walkthrough used 5,200 matches and 8,320 submissions. It alternated stealing and declining the paid agenda across the pairs.

The scripted profiles use reduced motion. Both live walks also passed with `WALK_MOTION=1` at 382×580, 568×320 and 1280×720 in both browsers. Archives alternated the preferred hand across locales. Both engines resized the Duo from 382×580 to 669×867 and back with a payment pending. The short protection sweep alternated hands. Rewind checks included long German and Catalan entries on narrow screens. The first decision being undone stays above the last decision kept. Long details can scroll without moving the answers.

The browser scripts use emulation. They check accessible names, visibility, input and game state. They do not test physical devices or a running screen reader. Archives uses hit-tested DOM clicks for draft edits and native input for confirmation. Manual breaker options use the context-menu keyboard shortcut on touch profiles. Setup and intervening steps can use the match API. High system load and double-tap protection required isolated reruns of some positions. The stable-key and payment assertions apply on every run.

The complete three-worker suite passed all 10,404 tests, including the original frozen positions. Both the production build and the final rebuild using the verified media manifest passed, along with the card audit, language and packaging checks, and release-note validation. The read-only local save check could reopen all 82 eligible games, reissuing offers where needed. New break captions preserve a quoted sacrifice alongside the credit cost. Old records remain unchanged.
