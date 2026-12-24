# Trace Seven

Trace Seven is an unofficial, local-first Netrunner game for one or two players. The name refers to the strength-seven trace on Scapenet and the seven agenda points needed to win a standard game. Choose **Learn to play** for guided practice or **Campaign → Begin campaign** to play Second Shift. Click a card with a solid badge to take that action. An outlined badge with ↗ lets you choose or review the play first. Use ⓘ to read the card and see its other plays first.

[Start](#start) · [Play](PLAY.md) · [Controls](CONTROLS.md) · [What’s new](#whats-new) · [Report a bug](PLAY.md#report-a-bug)

| Task | Guide |
| --- | --- |
| Make a change | [Shared implementation paths](#shared-implementation-paths) · [Code map](#where-to-make-changes) · [Checks by area](CHECKS.md) |
| Add content | [Card authoring](engine/cards/README.md) · [Formats](FORMATS.md) · [Translations](#card-translations) · [Puzzles](PUZZLES.md) · [Campaign](story/RULES.md) · [Heist](HEIST.md) |
| Work on play or performance | [AI decisions](AI.md) · [Saved matches](REPLAY.md) · [First load](COLD_LOAD.md) · [Board motion](ui/table/MOTION.md) |
| Run a server | [Rust backend](rust/README.md) · [Backups](#postgresql-and-backups) · [Security](SECURITY.md) · [Dashboard](#admin-dashboard) · [Publishing a release](#publishing-a-release) · [Deployment](#public-kubernetes-deployment) |

## Start

Run `./play` from the repository root for the [Rust server and rules engine](rust/README.md#local-play). For incremental builds use `TRACE7_BACKEND=native-dev ./play`. Open [the local game](http://127.0.0.1:4310). Stop it with Ctrl+C. Install current stable Rust, SQLite development headers, PostgreSQL, Node 22.13+ and npm 10+. The launcher installs missing build dependencies from the configured npm registry. Art, fonts and voices are included. It starts a private PostgreSQL cluster inside `game/.postgres` when `DATABASE_URL` is unset.

The native process uses separate tables and runs without Node or Bun after building the browser assets. See the [coverage and recovery limits](rust/README.md#native-server). The TypeScript implementation remains an independent test reference. The native binary does not load a second server or call a JavaScript rules engine.

The launcher builds missing files. After editing browser code, translations or artwork, run `npm run build` in `game/` and restart the local game. To reinstall dependencies and run the full local checks, use the following commands in `game/`.

```sh
npm ci --ignore-scripts --no-audit --no-fund
npm run check
npm run build
npm test
npm start
```

## Play

The [player guide](PLAY.md) covers solo modes, deck building, multiplayer, replays and privacy. For decisions at the table, see [controls and timing](CONTROLS.md) and [keyboard shortcuts](CONTROLS.md#keyboard-shortcuts).

### Open matches

See [resuming and closing matches](PLAY.md#open-matches) for player deadlines and the [security guide](SECURITY.md) for server-side enforcement.

## Shared implementation paths

Start from a similar working action. Follow it from the engine to the seat’s view, through the control and back to a saved answer. Extend that path when a case is missing.

1. **Decisions and recovery.** Put costs and eligibility in the [Game API](engine/api.ts) and build prompts with [effects](engine/effects.ts). Keep stable [choice identities](engine/choices.ts) independent of captions, menu order and locale. Store the rule facts needed to resume. Reopen the choice with the [saved pool and format](REPLAY.md#pinned-rules-and-public-formats). Check both accepting and declining after a restart.
2. **Visibility and attribution.** Use the [seat projection](engine/projection.ts) for players, hints and bots. Preserve copy handles and cause links through nested effects, including a source that trashes itself. Derive [log text and receipts](REPLAY.md#tracing-an-outcome) from those facts. Check what the opponent and spectator can deduce.
3. **Board controls.** Use [shared controls](engine/cards/README.md#shared-board-controls) for [amounts](ui/table/amountOffers.ts), [splits](ui/table/splitOffers.ts) and [repeated actions](ui/table/repeatAction.ts). Resolve the encountered ice through [runIce](decisionLabels.ts) and visible cards through [board references](ui/table/boardReferences.ts). Show the normal action with its localized reason via [DisabledButton](ui/DisabledButton.tsx) or [UnavailableButton](ui/cards/Unavailable.tsx).
4. **Language.** Keep structured messages until rendering. Pass the public card ID and face to `language.title`, preserve `LocalizedTitle` through helpers and use `cardLabel` for native text. Include accessible names, hover text, disabled reasons and log details. Follow [the terminology guide](TERMINOLOGY.md) and [translation checks](#card-translations). Switch languages with the same prompt open and check a translated name shared by two cards.
5. **Performance.** Keep [optional work off the opening board](COLD_LOAD.md#keep-optional-work-off-the-opening-board). Share small helpers without importing a whole screen. Preserve component identity, limit subscriptions to changing data and [keep encounter controls in place](ui/table/MOTION.md#keep-encounter-controls-in-place). Check rapid input, interruption and reduced motion. Compare measured requests, timings and layout work on the same scenario.

Choose the [checks for the affected paths](CHECKS.md). Investigate changed audit results before updating reviewed evidence. Record the measured difference and any gaps.

## Where to make changes

| Area | Start here |
| --- | --- |
| Match and turns | [Match](engine/match.ts) owns the seeded board, pending decision, turn order and priority. [Actions](engine/actions.ts) builds the legal menus. |
| Card effects | [Card definitions](engine/cards/README.md) use the [Game API](engine/api.ts). [Reactions](engine/reactions.ts) matches simultaneous effects, rechecks sources and resolves them in player order. [Turn history](engine/turnHistory.ts) counts occurrences even when the observer is inactive. |
| Installs and costs | [Install planning](engine/installPlan.ts) quotes and validates selections. [Installation](engine/install.ts), [memory](engine/memory.ts) and [rez](engine/rez.ts) resolve them. [Payments](engine/payments.ts) allocates credits and groups reactions to one cost. |
| Runs | [Run phases](engine/run.ts) govern movement, success and run end. [Encounters](engine/encounter.ts) handle subroutines and nested encounters. [Access](engine/access.ts) handles breaches, steals and trash options. |
| Encounter controls | [runIce](decisionLabels.ts) finds the public encounter copy, including hosted ice and the temporary face on access. Use the [subroutine picker](ui/table/Subroutines.tsx) and [encounter target](ui/table/runTether.ts) for all three locations. |
| Hosting and persistent effects | [Hosting](HOSTING_AUDIT.md) uses the same [attachment controls](ui/table/HostedCards.tsx) in the rig and server roots. [ActivePlayPlate](ui/table/ActivePlayPlate.tsx) shows public Currents and Lockdowns. Both open the card details without disturbing a pending decision. |
| Smart pauses | [Priority](engine/priority.ts) applies private preferences and public board stops. Card definitions advise Smart when to pause. [Breaker logic](engine/breakers.ts) ranks legal plays. |
| Hidden information | [Board projection](engine/projection.ts) controls card visibility. Keep projection callbacks read-only. A frame shares active card lists and signed offer keys across viewers, builds each view separately and discards those inputs before play resumes. Headless games skip queued-click previews and explanations for unavailable actions. [Server projections](server/model.ts) control access to seats and match history. |
| AI and hints | [AI entry point](ai.ts) and [strategy guide](AI.md) |
| Server requests | [Server](server.ts) coordinates authorization, receipts and post-commit updates. [Commands](server/commands.ts) assigns request budgets, checks seats and validates move plans. [Rooms](server/rooms.ts) and [solo setup](server/solo.ts) handle their respective game modes. [Board publication](server/boardPublisher.ts) sends each authorized socket its perspective. |
| Recovery and accounts | [Match storage](server/matchStore.ts) owns transactions and live engines. One [archive worker](server/archiveWorker.ts) serves logs, rewind pickers, replays and the admin directory on a separate read-only connection. Applying a rewind, subscribing to a live game and closing a report stay on the gameplay connection. [Accounts](server/auth.ts) owns sessions and transactions. [Account helpers](server/accounts) validate inputs, verify credentials and serialize profiles. |
| Archive reads | [Command policy](server/archiveCommands.ts) defines access and routing. The [reader](server/archiveReader.ts) checks grants in the read transaction. The [timeline](server/timeline.ts) resolves parent links, the [branch cursor](server/archiveBranch.ts) streams deltas and [board storage](server/boardStorage.ts) verifies positions. [History](server/history.ts) builds rewind and replay responses. [Archive logs](server/archiveLogs.ts) owns the per-viewer captions, checked positions and page cursors. |
| Game outcomes | The engine records a [win condition](outcomes.ts) separately from the caption. Use the condition for progression, AI evaluation, stats and match controls. Older journals and replays are decoded by the same helper. |
| Action and outcome links | See [Tracing an outcome](REPLAY.md#tracing-an-outcome). A public card play, ability or fired subroutine has an opaque action key and its original copy handle. Events, payments and winning results keep that action through nested effects, self-trash and recovery. Dependent receipts identify the specific event that caused them. The server evaluates [achievements](achievements.ts) from fresh public outcomes and keeps progress by revision. Each viewer’s event count advances only on observations visible to them. Captions have a separate count and retention window. |
| Board feedback | Connect payments to plays by the disclosed card ID and payouts to installed copies by their public slot. See [per-player events](engine/transcript.ts), [event windows](engine/eventWindow.ts) and [visible board changes](ui/table/boardChanges.ts) |
| Identity headers | [Masthead](ui/table/IdentityMasthead.tsx) chooses the longest wording that fits. Add [reminders](ui/table/identityReminders.ts) for each public face in catalog order. Write each short and wide line as a standalone reminder. When an ability already has a button, the owner variants can cover a second ability or a restriction instead of repeating the button. [Coverage](tests/ui/identityReminders.test.ts) checks face changes and secret campuses. |
| Recorded decisions | [Action identities](engine/choices.ts), [private timing state](engine/restore/positionTiming.ts) and [save verification](server/recording.ts) |
| App and player state | [App](main.tsx) composes [navigation](ui/navigation.ts), [profile sync](ui/profile.ts) and the [socket client](ui/client.ts). [Frame](ui/Frame.tsx) owns shared navigation and dialogs. |
| Board animations | [Animating the game board](ui/table/MOTION.md) explains how to handle early input, continue a moving card and clean up when the viewer changes or rewinds. |
| Animated artwork | [Motion preferences](ui/motionPreferences.tsx) control scenery, card illustrations and recurring highlights. [Scene sources](ui/art/sources.ts) list each painting, background and tile for the renderer and the release build. The [scene frame](ui/art/SceneFrame.tsx) aligns the still painting and moving layers, waits for background images to decode and pauses when covered or offscreen. [Home](ui/art/homeFigures.ts), campaign ([early](ui/art/earlyFigures.ts), [late](ui/art/lateFigures.ts)) and [Heist](ui/art/siteFigures.ts) share [character cutouts](ui/art/CharacterLayers.tsx). Draw in painting coordinates and pivot at a point of contact. For continuous motion, move the HTML frame around a static SVG cutout. Check Chrome with the browser running at 2× display scale. Emulating a 2× viewport alone can miss SVG repaints. |
| Scenery | When a moving part exposes the background, supply the paint behind it separately. In storm scenes, move clean cloud layers behind the [rain](ui/art/Rain.tsx) to keep the drops falling independently of the wind. See the [puzzle workbench and hand](ui/art/PuzzleHand.tsx), [campaign props](ui/art/StoryProps.tsx) and [cloud banks](ui/art/HarborAir.tsx). Keep moving parts on the same clock as their effects. [Train carriages](ui/art/rail.ts) follow two points along the track, [boat wakes](ui/art/Wake.tsx) follow the hull, and [reflections](ui/art/Reflections.tsx) sample the painted water. [Projections](ui/art/Projection.tsx) trace display glass. |
| Board interactions | [Match screen](ui/MatchScreen.tsx) owns one table and its [replay](ui/table/Review.tsx). See [controls](ui/table/useTableControls.ts) and [card routing](ui/table/board.ts) for board gestures and [rendering and layout](ui/table/MOTION.md#keep-the-board-responsive) for the table’s component boundaries and browser benchmark. |
| Campaign | The [chapter registry](story/index.ts) maps saved chapter numbers to [story scripts](story/chapters). The [course](story/course.ts) defines seat changes, progress and how to resume. The [lesson registry](story/lessons.ts) supplies the guided openings. The [scene UI](ui/campaign) separates dialogue playback, briefings and the journal. |
| Decks | [Skirmish](ui/skirmish.tsx) and the [workshop](ui/decks.tsx) use the [format guide](ui/formatRules.tsx) and [deck rules](catalog.ts). [Draft handling](ui/deckDraft.ts) preserves conflicting edits. The [catalog](ui/deckCatalog.tsx) uses [ranked search](ui/workshop/search.ts) and shares [quantity controls](ui/workshop/cards.tsx) with the deck and card details. |
| Player controls | [Account UI](ui/account.tsx) manages session changes and guest transfer. [Forms and profile](ui/account) collect input and show recovery and sync status. |
| Styles | [Shared styles](ui/style.css) set the page and board layout. Keep scene classes and keyframes in `*.module.css` files beside the artwork. Import each module as a namespace and use static references like `styles.sluiceGlint` so missing names fail the build. |
| Menus | Use [Select](ui/Select.tsx) for single-choice dropdowns. The [shared menu styles](ui/select.css) cover the field and the open list. Browsers without customizable pickers and players using forced colors keep the system menu. |
| Keyword help | [Definitions](ui/table/lessonTerms.ts) and [inline help](ui/table/keywordText.tsx) use the [tooltip control](ui/table/Readout.tsx) in the card inspector, guide, encounters and match instructions. Explain the rule or action. Mention layout only when it helps players find or use a control. Keep nested actions out of buttons. The subroutine selector pairs passive keywords with a separate info button. |
| Board references | [Visible copies](ui/table/boardReferences.ts) come from the current seat. Match the selected copy or current ice before highlighting multiple copies. [Locating a card](ui/table/useBoardReferences.ts) never selects or plays it. |
| Inline symbols | Use `richText` for action and card text with icons. Use `text` for native tooltips, accessible names and search. Store prices in the structured action fields and keep captions separate from choice IDs. |
| Credit symbol | [One gem shape](data/creditPath.json) is shared by the SVGs and the inline font for `₡`. After editing the shape, regenerate the bundled glyph with `python3 design/credit.py` using fontTools. |

### Card pool and recovery

The [card pool](engine/cardPool.ts) is fixed when a match starts. Each playable position stores one version number. Naming a card, swapping identities, choosing a subtype and checking possible hidden defenses use that version, even after a restart or rewind. The [first registry](engine/cardPool2026.json) lists designs in order, their public formats and when each design and subtype became available. To add cards or rotate formats, register a new manifest and advance the current version. Leave released registries and the legacy fallback unchanged. The [pool tests](tests/engine/cardPool.test.ts) check compatibility and the current catalog.

Recovery uses the position’s pool, then the match’s saved pin. A game that predates both uses the original 613 designs and its recorded public format. Continuing or [rewinding the match](tests/server/cardPoolRewind.test.ts) saves the recovered version. Reading a replay leaves the original recording unchanged.

### Development checks

Run `npm run check`, `npm run build` and then `npm test` from this directory. [Tests](tests) are grouped by area. The Node test clients use the development dependency `ws` and start Bun servers in disposable PostgreSQL schemas. The production build checks ruling coverage from the in-process suites. Browser code should import shared timing labels from [timing.ts](engine/timing.ts) and consume seat views. The private engine and card programs belong on the server.

`npm run check` starts with a [packaging check](deploy/check-packaging.mjs). Run it alone with `node --experimental-strip-types deploy/check-packaging.mjs`. It reads the [Dockerfile](deploy/Dockerfile) and its [context allowlist](deploy/Dockerfile.dockerignore) and shows the shortest import chain to a file missing when a build or test runs. It also checks the production server, database initializer and the Docker rules for every source file in the public media catalog. Keep shared rules in `engine/` or `puzzles/`, restore code in `engine/restore/`, and tests that need server services in `tests/server/`.

The check follows relative imports, re-exports and literal dynamic imports. It also follows loaders and workers to their own imports when the script is a literal relative path, as in `register('./audit/tsx.mjs', import.meta.url)` or `new URL('./archiveWorker.ts', import.meta.url)`. It skips type-only declarations and the two local media-rendering paths. Update the [source selection reader](deploy/stage-files.mjs) if you change the Dockerfile’s copy conventions. Linux image tests still cover installed packages, generated assets, computed paths and files read at runtime.

Run `npm run test:profile` for the same suite with the slowest files and individual cases. File times include worker startup and teardown. They overlap, so their sum can exceed the elapsed time. The workers reuse Node’s compile cache in the system temporary directory. Set `NODE_DISABLE_COMPILE_CACHE=1` to compare uncached runs. To profile one file in isolation, run

```sh
./with-bun ./postgres run node --experimental-strip-types --test --import ./tests/auditGameplay.ts --test-reporter=./tests/audit/profile.mjs tests/server/auth.test.ts
```

The [release build](deploy/Dockerfile) also runs rules and recovery directly in Bun, and [CI](../.github/workflows/production.yml) runs a Bun server subset. Add `--reporter=junit --reporter-outfile=/tmp/trace7-tests.xml` to a `bun test` command for per-case times or `--timings=/tmp/trace7-files.json --update-timings` for per-file times. See the [timing results](CHECKS-archive.md#test-runtime--december-8-2026).

The game and the Playwright walkthroughs use the [same browser bundler](ui/bundle.ts). Always pair JavaScript with the stylesheet from the same build because CSS Module names can differ between entry points.

For all UI changes, follow the [responsive UI checks](CHECKS.md#responsive-ui-checks) across phone, landscape, iPhone Duo, flat foldable, tablet and desktop layouts. [Frame styles](ui/frame.css) enable the square layout for continuous viewports at least 560 CSS pixels in each dimension, up to 1080 pixels wide, with a width-to-height ratio from 4:5 through 5:4. Matches also use that row on taller inner screens down to 7:10 and under 940 pixels tall. [Handheld match styles](ui/table/handheld.css) position the controls and status on landscape and split displays. A reported fold, even one with no gap, determines the pane boundaries. The Playwright walkthroughs mute speaker output while keeping playback timing intact. For one-off browser checks, load the [same script](tests/audit/muteAudio.js) before navigation as shown in the [audit instructions](CARD_AUDIT.md#reproduce-the-checks).

### Card artwork

Card art uses the [shared catalog](cardStyles.ts). Register a stable style ID, a slot shared by its mutually exclusive looks, and the catalog card IDs and optional face numbers to replace. Use a single slot for a transforming family. Each print supplies still art and can include a separate animated image in `motion`. [Overdrive](server/overdriveMotion/index.ts) animates independent layers inside the illustration. Keep costs, text and the frame fixed. Include both images in the media export. The [Heist set](heist/overdrive.ts) supplies its own earn condition. The [match writer](server/rewards.ts) records earned IDs for each player. Profiles keep equipped IDs and prior unlocks. [Artwork resolution](ui/cards/artwork.ts) uses only visible faces and leaves card definitions, deck lists and replay data intact. These are local presentation preferences. Before displaying other players’ styles in multiplayer, verify ownership on the server and resolve each seat separately.

### Browser builds and downloads

Edit `game/index.html` to change the page shell. The build writes `public/index.html` with a SHA-256 URL and a matching subresource integrity attribute for each JavaScript and CSS bundle. The browser checks the bytes before executing the script or applying the stylesheet. Printed cards, voice clips, illustrations, fonts and icons use the same naming scheme. Replacing a clip or redrawing a scene gives it a new URL. These immutable files can be cached for a year. The HTML revalidates and account responses use `no-store`.

Every open tab can receive updates for the player's other matches. The browser keeps the board at the current seat and at most one other incoming board, since a new deal can arrive just before navigation. Reopening a match requests its current state. Match history and saved games are unaffected.

The [tab icon](public/favicon.svg) matches the header mark. When updating it, export the ICO at 16, 32 and 48 pixels and the Apple touch icon at 180 pixels with a solid background. All three files ship with the game.

On both public game domains, the browser loads these files from `/static/<sha256>.<ext>` on the same host. Cloudflare serves them from R2 through its CDN. Local play serves the same URLs from disk. PostgreSQL stores no browser bundles.

The game server also serves generated data at `/packs/<name>/<sha256>.json` and optional scripts at `/modules/<name>/<sha256>.js` from `public/packs`. The main script pins the data digests. The HTML pins the optional script digests. Both the server and browser verify the bytes, and the URLs cache for a year. A tab can keep using unchanged or cached files. If a release replaces a file the tab has never downloaded, refresh to get the new version. See the [cold load measurements and benchmark](COLD_LOAD.md).

The [browser linker](ui/linkModules.ts) combines shared code into one entry for Home, Skirmish and the table. Hints, secondary screens and replay import load on demand. Each [optional script](ui/loadModule.ts) imports shared bindings from the same version of the main script. They share React contexts, the catalog and CSS Module names. A failed script request can retry with the same integrity check.

The [lockfile](package-lock.json) pins npm versions and integrity checksums. Keep the [dependency notices](NOTICES.md) in sync with it. The build reads card art, card text and rulings from the sibling [library](../library/README.md) and [reference index](../reference/README.md). Gameplay needs no external services or model credentials.

### Saving a move

[Replay storage](REPLAY.md) explains how playback and recovery work. Replays show recorded outcomes alongside current card text and art. After an erratum, the wording can differ from the effect you see.

[Live recovery](REPLAY.md#resuming-a-live-match), playback and rewind share one PostgreSQL history. Revision zero stores the opening position. Each later step stores the move and changes from its parent, including what each viewer could see and the private state needed to keep playing. The server checks the position hash and restores the open decision, interrupted transactions and progress of active abilities. The installed rules build the legal choices and determine what happens when the player answers. If an update changes the offer, stale buttons stop working without rolling back a move.

Eligible finished matches can reopen for 30 minutes. The [retention worker](REPLAY.md#retention) then removes recovery state while preserving the recorded views.

Before changing builds, back up the complete database, including native match history and signing secrets. Test a restore in isolation. The [TypeScript save check](REPLAY.md#checking-an-update) applies to reference databases. See the [native recovery model](rust/README.md#native-checkpoint-format) for Rust games.

[Match persistence](server/saveMatch.ts) stores a decision, its compressed step and the updated match in a single statement. The surrounding transaction also protects the retry receipt and notifies other pods on commit. [Receipt pruning](server/receipts.ts) checks for excess before ordering old entries, preserving the 512-entry limit per owner. Only signed-in players take multiplayer presence leases. The separate report mail pool keeps its one connection across quiet polls.

The gameplay connection [pipelines ordered statements](server/pipeline.ts). A warm, single-decision player move waits for five groups through commit and one more to deliver both local boards.

1. Begin at read committed, take the shared account lock, take the owner's receipt lock only if the session is valid, and look up the request ID. Reject an invalid session before using the lookup. An authorized retry returns the saved result without applying another move.
2. Lock and load the match. Check the seat, branch and revision. Restore the engine once and validate the choice from the acting seat's view.
3. Build the new frame for recording and delivery. Save the position and retain its row identity and serialized metadata with the frame. A compound move records each decision and keeps its final frame for delivery.
4. Write the receipt and notify other replicas in the same transaction.
5. Check the session deadline in memory and commit.

A move or Heist abandonment requires an active connection through authorization and the start of dispatch. After that, a network drop can lose the reply but does not cancel the action. A solo start, solo rematch or room creation can also survive a disconnect during authorization. The shared account lock orders these actions against logout and guest-seat claims. If the session expires before the server submits the commit, both the position and receipt roll back. Other socket writes still require a live connection at commit.

On reconnect, the original receipt takes precedence. For solo starts, solo rematches and room creation, a [duplicate check](SECURITY.md#retry-ledger) outlives the receipt. Reconnecting can finish an interrupted start without creating another game or room. Admission and guest limits still apply.

Without a receipt, the server can recover moves, rewind requests and answers under the same seat and board locks. Ordinary decisions must match the original revision and branch and advance the revision. This prevents a second application even after receipt eviction. Concede and Abandon accept an earlier revision of the same branch. A concession requires a live game and abandonment also checks the current Heist and its permanent abandonment flag. See the [recovery tests](tests/server/replicas.test.ts) and [database restart test](tests/server/databaseRestart.test.ts).

Each advisory lock and its protected read are separate statements. If a lock waits, the read sees the previous holder's commit. Drain every submitted statement before rollback or connection reuse.

Only a successful commit makes the saved frame available to the [board publisher](server/boardPublisher.ts). [One read](server/session.ts) checks the local recipients and the exact match row (`id`, `xmin`, `ctid`) at the same snapshot. For a finish, the publisher expands and verifies the final compressed step against its parent, delivers the recorded perspectives without live controls and releases the temporary inputs. The row identity is only for immediate publication. A private setting or invitation can change without advancing the board revision. A changed row, cold portraits, an admin feed, a reopened result or a remote notification uses a fresh repeatable-read transaction.

Both paths finish reading before sending any boards. The sender rechecks socket deadlines and encodes one private update per seat for that player's tabs. Spectators receive only their authorized perspective. Activity-only lobby refreshes share a queued job after board delivery. The acknowledgement confirms the original move even if the board has since advanced. A delivery failure queues a fresh read of the latest board. A second failure asks affected sockets to reconnect. [Measurements and failure checks](CHECKS-268.md#move-transactions-and-board-delivery--december-14-2026).

[Bot turns](server/botTurn.ts) plan from the scheduled offer using a copy of the bot's memory, before opening the write transaction. The gameplay queue still serializes the work. Once the match is locked, the server checks the human is online and compares the saved match with that offer. A changed match gets a fresh turn. Only a current decision can commit memory and a move together.

[Opponent moves](server/opponentSteps.ts) records the span of a public opponent play in live AI games. An automatic turn and **Next move** use the same bot planner, move writer and seat-specific event stream. Only a pause at the current revision stops the timer. Next consumes that pause under the match lock and cannot submit a human choice. The setting and pause stay outside recorded engine decisions.

New AI games use the [shared pace preference](ui/pacePreference.ts). Lessons have a separate browser setting. An explicit Auto or Step by step choice in any other AI mode carries over to new non-lesson games through the profile or guest storage. Older saves keep their pace. Only the human seat receives the signal for the opening decision. The [blocking tip](ui/table/useGameTip.ts) uses the existing one-time claim and skips players who already chose a pace. A lesson cannot consume the claim.

Replicas keep the latest position and live engine in memory. After reading the match, an exact warm head can reuse the engine's parent and actor without fetching the frame. Publication still takes a fresh snapshot and checks each recipient's access. A replica one move behind advances from the head row. A cold replica applies the stored changes from the opening once. A rewind selects an earlier position on the branch. These operations never replay historical inputs. A valid recording remains watchable even if the current build can no longer resume its active abilities.

The production image uses `GAME_COMMIT_SHA` as the build ID. Local development hashes the server source trees and game data. A compatible engine can resume or rewind a v3 match in either direction across releases. If the available choices change, the server issues fresh keys and rejects stale clicks.

## Rules and content

Run `npm run check:cards` to verify the [constructed card audit](CARD_AUDIT.md). The [outcome table](bench/constructed-outcomes.tsv) lists the named test for each measured rule across all 2,014 designs, including those without published rulings. The [earlier per-card results](bench/card-audit.csv) list the desktop and touch controls exercised in the original six-cycle review.

[Card rules](engine/api.ts) implement costs, queries, effects, modifiers and triggers in TypeScript. The [registry](registry.ts) maps canonical card IDs to modules. The server, simulations and tests run the same rules.

Each [decision](engine/effects.ts) pairs the rule that offers a choice with the rule that applies its answer. A playable position identifies the open choice and progress of each active ability. For example, during a psi game the server can restore the sealed bid, rebuild the Runner’s legal bids and continue with payment. Menus and prompts are generated when the decision opens. See [adding a card](engine/cards/README.md#active-card-abilities) for examples and the [recovery guide](REPLAY.md#resuming-a-live-match) for the private data format and compatibility across updates.

An HMAC-based stream produces reproducible random choices and opaque handles. PostgreSQL transactions bind revisions, branches and duplicate command receipts to the seat. React renders cards and controls. CSS and the Web Animations API animate card movement, runs and scoring. Rules never wait for animation.

The [build manifest](public/manifest.json) identifies the release, deck IDs, card IDs and ruling references. The build checks registration, art and decklists. It requires a translation of each published ruling in every language and either a passing named test or an explicit exclusion. The inspector shows the ruling and verification status. Test names and exclusion notes stay in the build manifest. The game includes the field guide and card rulings and does not package the standalone Comprehensive Rules document. Data and legality use the [bundled NSG snapshot](../library/nsg/README.md) of November 16, 2026 and Comprehensive Rules 26.03. There are 606 NSG designs and seven reprints of earlier designs. The [historical expansion](CARD_COVERAGE.md) also indexes the 2012 Core Set and later products. The manifest maps row numbers to passing tests under `cases` and records the reason for each hidden entry under `excludedRulings`. Uprising booster entries are counted once. Standard with Vantage Point and No list retains the Open NSG rules.

Check the [format guide](FORMATS.md) for card pools and restrictions, the [deck library](lists.ts) for presets and the [card audit](CARD_AUDIT.md) for tested outcomes. The [campaign guide](story/RULES.md) covers chapter-specific rules. Use the current build and audits for totals, since lists and rulings change independently.

**This is a playable beta.** Tests cover individual outcomes and selected interactions. Take extra care with replacement effects, simultaneous triggers, nested runs, changing positions, hosted cards and hidden information at skipped priority windows. See [card audits](CARD_AUDIT.md), [campaign rules](story/RULES.md) and [recent checks](CHECKS.md).

[AI decisions](AI.md) depend on the seat and difficulty. In Skirmish the Hard opponent can use the other deck’s starting counts. The Runner’s [remote estimate](AI.md#learned-model) uses a model trained offline. Unfamiliar combinations can still lead to poor recommendations.

Card text, illustrations, frames and proper names remain the property of their respective owners. See the [asset provenance](../library/art/README.md). The local card library does not grant redistribution rights. Campaign illustrations were generated for this project. Barlow font licenses are in `public`. See the [npm dependency notices](NOTICES.md).

### Historical cards

Search **2012** in Decks for the seven original faction lists. **Eternal → Vantage Point → No list** combines all 2,014 constructed designs from the 2012 Core Set through Vantage Point. The two additional System Gateway teaching identities remain in their fixed decks. Use **Filters** and **Entire catalog** to browse every set, including reprints and designs labeled **Catalog only**. The 28 campaign-exclusive Terminal Directive designs, 9 draft identities and 1 NAPD multiplayer identity are for reference and cannot be imported into a deck. The ordinary Terminal Directive expansion and reprints in other products remain eligible. The inspector gives a short explanation, the full questions and answers in the selected language under **Full ruling**, expandable English source text and a NetrunnerDB link for retained historical entries. NSG verification and passing a Trace Seven test are separate indicators. See [row reviews](data/historicalRulings.json), [source updates](data/rulingUpdates.json) and [current NSG rules](https://rules.nullsignal.games/). Of 541 historical entries, 504 appear in the inspector, 36 are superseded and Cold Read #969 has no text. Tests cover today's behavior for every nonempty entry. Source hashes flag changed historical answers for review. Square brackets in edited English entries mark corrections to examples, rule references, timing or zones. The build requires an explanation and a full translation for every retained historical entry in each language pack. See [coverage by product](CARD_COVERAGE.md) and [format rules](FORMATS.md).

Run `python3 data/generate.py` to index the library. After implementing a design in `engine/cards/historical/`, run `node --experimental-strip-types data/historicalRules.mjs` and `node --experimental-strip-types data/coverage.mjs`. Exercise the rule and its saved decisions before enabling it. If an exchange puts both sides over the agenda point threshold at once, the result, replay and player records show a draw. The original pools, print IDs and name choices in saved matches remain distinct.

### Card translations

Consult the [translation and card terminology guide](TERMINOLOGY.md) for glossary sources, printing codes and language-specific choices. Match the names players see on the board, in the Field Guide and on their printed cards.

The [language picker](ui/i18n/language.tsx) stores the device preference and follows browser language changes. When opening a non-English game, the browser connects to the game and loads the selected language in parallel. The first board waits for its text and printing URLs so it only requests the right images. A failed first download falls back to English. During a switch the last working language stays on screen, including after a failed download. Retry from Settings. Switching preserves the active match and reuses packs already loaded on the page.

The [browser build](ui/bundle.ts) keeps titles, card IDs and deckbuilding statistics across sets available for search, validation and recordings. An older card pool, inspection or rules search can request [historical card text](ui/cards/historicalRules.ts) in English and the selected language. Subsequent language switches on that page include historical text as well. The inspector loads the English ruling index on first use and downloads the selected language's answers when the player expands a ruling list.

The browser requests a language's historical art index only when an older printing is used, including a pinned printing in a Standard game. The first image and its full-size preview can use the named image routes while the index loads or if it fails. The release server redirects those routes to the published images. The server catalog and replay data retain their original paths.

Add short interface messages in the [locale order](ui/i18n/messages.ts). Pass values separately, as in `t('Locate {name}', { name: title })`. The formatter substitutes values once, so names containing dollar signs or braces stay literal. For ambiguous labels, use `phrase('Match', 'Bids match')` or `phrase('Match', 'Match trace strength')`. The first argument is the English label. The second selects a translation specific to that use. A campaign line can supply a `meaning` the same way while keeping its recording and English subtitle intact.

Use `language.inline` when a translated sentence includes a React element. Give `LessonText` the English source and any values for authored lesson prose. Pass `language.parts(message)` to `LessonContent` for gameplay captions. The [renderer](ui/i18n/log.ts) keeps card and server references attached to their slots in translated word order. The board resolves them against readable targets only. Authored prose without references can link an unambiguous name. Use `names` only on trusted game prose. The language’s `text` helper expands game symbols for accessible labels without looking up the surrounding text again.

Build live questions, hints and actions with [messages](engine/messages.ts). For example, use `msg('Install {0}?', cardName(card))` with the card visible to that seat. Use `named` for named slots, `joinMessages` for independent clauses and `labeled` for an action. Pass questions directly to `pick`, `choose` or `yes`. For a custom decision use [promptFields and hintFields](engine/api.ts). Pass the live piece to capture its current face, or pass the already disclosed print. Reserve `cardAlias` for abbreviated and historical names with no design. A card slot carries the visible title and, for titles shared with Heist systems, the public catalog design and face. Keep copy handles, command keys and hidden information out of messages. Only a card slot looks up a printed name. Literal values, including player names, remain unchanged.

Build [log entries](engine/logMessages.ts) with an event kind, acting side where applicable, and one or more message clauses. Use the amount and card helpers to keep quantities, emphasis and links attached when a translation changes the word order. Supply each audience’s own entry to the [transcript](engine/transcript.ts). A private receipt must never supply a slot to a public one.

Use `language.translate(message)` or `language.label(action)` in the interface. This path looks up the exact key and inserts arguments once. Use `language.parts(message)` for linked or emphasized text. Pass a number to quantity slots so plain text, links and inline elements use the same plural form. Translate deck requirements and raid instructions as complete sentences. The language check includes every bundled puzzle title, hint, insight and note as well as the shared goal and intel templates. Use a whole prompt for each distinct choice rule, including exact counts, upper limits and unrestricted selection. Carry variable diagnostics as messages through [errors](engine/messageError.ts) and render with `language.diagnostic`. The [recording codec](engine/recordedMessages.ts) stores each message once and generates English on read for compatibility, search and recovery. Register new caption pairs in `visitCaptions` so promotion, storage and playback handle the same fields. Never derive a new prompt or event from rendered wording. See the [schema rules](REPLAY.md#evolving-replay-records) and [one-time conversion](REPLAY.md#migrating-v3-messages) before changing stored captions.

The [glossary](ui/table/lessonTerms.ts) uses the original sentence to distinguish concepts with the same translation. An ambiguous word without enough context stays unlinked. Searching the field guide shows the matching definitions. Preserve the original sentence when rendering translated text with `displayKeywords`.

Edit longer text and gameplay messages in the JSON language files. Use the English template as the key. Translations may reorder placeholders and must retain each one. Store card rules once per line, preserving spaces and symbols such as `[credit]` and `[subroutine]`. A complete multiline translation takes precedence when a ruling needs the full context. Only the rules formatter falls back to translating individual lines. An unknown interface key keeps its source wording.

[Replay import](REPLAY.md#older-downloads-and-browser-clients) upgrades older files in memory, independently for each perspective. The [legacy vocabulary](data/legacyMessages.json) and [legacy log reader](engine/legacyLog.ts) recover messages from old text. Unknown captions retain their original wording. New games, [the match log](ui/i18n/log.ts) and [its inline details](ui/table/feedbackText.ts) carry structured data across language changes. [Artwork selection](ui/cards/artwork.ts) gives an explicitly equipped style precedence over a translated stock face.

Give card UI components a public reference or a `LocalizedTitle`. Use `language.title(face)`, `language.title({ id, face })` or `language.card(card).title`. Keep this type through each helper. At a native text or accessibility slot, `cardLabel(title)` checks it without adding markup. Keep counts, locations and other prose separate. For undisclosed cards use the seat projection or `language.hiddenTitle`. Search and exports can request `canonicalSpelling(card)`. This and the untranslated or unqualified printing spellings cannot fill a card-name slot. See the [compile-time checks](tests/ui/cardLabels.types.ts).

Use the [interface slot checks](tests/checkInterface.ts) when adding data-driven text. Prefer a literal template or a finite set of templates. Use `catalogKey(key)` only for an existing catalog entry selected at runtime, such as a chapter heading or a server diagnostic. Use `opaque(value)` for player-entered text, and `display(value)` for already formatted interface text. Never pass opaque data through `names`. Reserve that resolver for authored prose such as lesson and Heist briefings. Gameplay messages use `cardName` or a disclosed `cardAlias` so the viewer, including a replay viewer, sees the name in their own language. The wire format is unchanged.

For a blocked action, render [DisabledButton](ui/DisabledButton.tsx) with its localized label and reason, or [UnavailableButton](ui/cards/Unavailable.tsx) for a card ability. Neither accepts a game command. Native disabling requires [pending](ui/disabled.ts) for temporary waits or `visibleLimit` for a bound already shown in the interface. Declare the visible evidence (position, count, selection, input, status or unchanged value). Preserve `NativeDisabled` through props and use `NativeControl` for forwarded attributes. The [control check](tests/checkDisabled.ts) rejects raw booleans, unclassified spreads, and ad hoc `aria-disabled` commands. Setting ARIA alone does not stop activation.

Run `npm run check` for [language coverage](tests/checkLanguages.ts) and [gameplay source checks](tests/checkGameplay.ts). These check literal keys, finite sets of interface keys inferred by TypeScript, argument names, placeholders, interface text, release notes and errors across all language packs. During `npm run build`, [the runtime audit](tests/auditGameplay.ts) checks the actual seat projections exercised by engine, heist and ruling tests. It rejects missing messages, invalid captions, legacy output and unresolved keys. Both checks run in the production image build. Cover new dynamic combinations in the relevant rules tests. Run `npm test` to include database migration, isolation and recovery scenarios.

Trace Seven’s own translations are unofficial. The game serves finished translations from its own files. It never sends prompts, chat or player names to a translation service. The first load of a language needs a connection to the game server. Voice recordings stay in English.

Some prompts, hints and rulings were drafted with an offline translation model. The [wording review](CHECKS-archive.md#translation-review--december-6-2026) compared every entry in the 12 language packs and interface dictionaries with the English source. Codex reviewed the text in parallel by language. Native speakers may still find mistakes. The verification status in the inspector applies to the source ruling. When reviewing a choice, compare it with the English action in context. Check who pays, who acts, whether the effect is optional, what quantity is allowed and when the effect ends. For example, “up to 2” lets a player choose fewer than 2.

[Null Signal Games’ card data](https://github.com/Null-Signal-Games/netrunner-cards-json/tree/dd06164a17d19fd798a00c4d6f18d49074f30e61/translations) supplies searchable names and the few translated rules available as text. Run `python3 data/translations.py` from `game/` to regenerate [the lookup](data/translations.json) from the local archive. It keeps text-only names even when they match English and records alternate spellings as search and import aliases. The inspector keeps the printed names and artwork for Cerebral Overwriter, Colossus and False Lead. For these three cards, both the inspector and the translated card image use the game’s translation of the current rules, which spells out the installation or click requirements omitted from older printings. If that translation is unavailable, the inspector shows the current English rules. The installer and browser need no translation service.

The [Chinese translation notes](TERMINOLOGY.md#chinese-card-text-and-printings) describe the community card text, glossary, Traditional Chinese adaptation and [alternate Simplified Chinese titles](data/zhHansAliases.json). Both Chinese language packs contain the revised rules. The game uses local copies of the text and images.

In the original 613-card pool, each of the 7,440 combinations of language and face has one title source. Use the language and printing code as the key, adding `/1`, `/2` and so on for alternate faces.

1. [Printed titles](data/printedTitles.json) cover 4,625 faces from translated printings. Transcribe the name and subtitle from the actual face, including names that match English. For example, the Traditional Chinese printing of Carpe Diem reads 把握良機. The archived name 把握時機 remains searchable.
2. The NSG archive supplies 263 titles used on locally typeset faces.
3. [Trace Seven titles](data/gameTitles.json) cover the remaining 2,552 faces. Include proper names and product codes that keep their spelling so a reviewed choice is distinguishable from a missing entry.

When adding a printing, compare the title and subtitle with the image, regenerate the archive lookup and remove any superseded game title. Run the [language tests](tests/ui/language.test.ts) and check search, import and previews in each affected language. Remove the corresponding [local flavor entry](data/printFlavor/) when an external printing replaces a locally typeset face.

The table below counts the original 613 cards and seven additional identity faces per language. See [historical printings](TERMINOLOGY.md#historical-printing-archive), [Reboot faces](TERMINOLOGY.md#reboot-faces) and [Heist illustrations](heist/ILLUSTRATIONS.md) for other artwork. The [source index](data/translatedArtSources.json) records 63 original publisher PDFs, a higher-resolution Catalan sheet and 344 Simplified Chinese images from Sneakdoor Beta. It pins the SHA-256 of each source, maps the sheets by page and skips superseded faces. The [local printer](data/localPrint.py) fills gaps using the English printing.

| Language | From translated printings | Typeset from English | Of those, with flavor text |
| --- | ---: | ---: | ---: |
| Catalan | 467 | 153 | 128 |
| German | 620 | 0 | 0 |
| Spanish | 289 | 331 | 274 |
| French | 486 | 134 | 112 |
| Italian | 337 | 283 | 231 |
| Japanese | 274 | 346 | 289 |
| Korean | 209 | 411 | 343 |
| Polish | 337 | 283 | 231 |
| Portuguese | 289 | 331 | 274 |
| Russian | 77 | 543 | 455 |
| Simplified Chinese | 620 | 0 | 0 |
| Traditional Chinese | 620 | 0 | 0 |
| **Total** | **4,625** | **2,815** | **2,337** |

The board uses a compact copy of the finished 750 × 1050 face. Open card details and select the image to enlarge it, including English cards with a single printing. Builds and games read [static card files](CARD_AUDIT.md#static-card-files). The browser preserves the chosen printing and loads the HD file on demand.

When artwork, typography or translated wording changes, use the [offline authoring commands](CARD_AUDIT.md#updating-the-static-files). Review the full-size proof first, derive the compact image from it, then check both sizes. The [Traditional Chinese rules panels](TERMINOLOGY.md#traditional-chinese-rules-panels) and [locally typeset faces](TERMINOLOGY.md#local-card-images-and-flavor-text) use the same process. Commit the paired faces and their digests together. Builds check for missing or stale images. Building and playing require no image processing tools, source downloads or print cache.

## What’s new

Select **Build #** next to the logo on the home screen to see the connected server’s build number, commit, first live time in your time zone and player-facing changes. **New** stays visible until you open the latest highlights in this browser. A maintenance build shows the most recent highlights with their original build number and date. It keeps your read status. Expand **Earlier builds** at the bottom for past releases. The title and close button stay in view as you scroll. Local development shows **Local**, the UI fingerprint and the time the server started.

If the connected server has different game files for your browser, **Update available** floats at the top of the screen. It leaves the board and keyboard focus in place. Choose **Refresh** to reload the current page, or **×** to dismiss the notice for that update in this tab. You can still refresh from **What’s new** on the home screen. Refreshing an imported replay closes it, so keep the original file. Server-only changes don’t trigger the notice.

If an update is available and the tab can’t read an online replay, it reloads once at the requested move and perspective. If it’s still out of date, **Refresh to retry this replay** brings back the notice even if you dismissed it. Imports and dialogs offer a manual refresh. Select the local file or reopen the dialog afterward.

### Publishing a release

Follow the [repository workflow](../AGENTS.md). Codex commits tested changes and pushes automatically by default. To handle pushes yourself on a particular Mac, run `git config --global --bool traceseven.manualPush true` on that Mac. This setting only guides Codex in this project. See [release workflow](#release-workflow) for the paths that trigger a build on `main`.

Use the [editorial guidelines below](#writing-whats-new) to decide whether to append an entry to [releaseNotes.json](server/releaseNotes.json). Give each entry a unique lowercase hyphenated `id`, a short `title` naming the feature and a nonempty `changes` list. Settle the English wording before translating the title and each bullet in all 12 languages.

Keep committed entries in order and unchanged. To correct an entry or combine several unpublished entries, append a replacement. Set `supersedes` to one earlier ID or an array of distinct earlier IDs. The release records all the IDs that ship together and shows only the replacement for the listed entries. Previously published notes stay unchanged. Before consolidating, check the serving build and compare the catalog with both sources of published IDs. Use a read-only connection to the deployment database.

```sql
SELECT change_id FROM game_release_changes
UNION SELECT notes_id FROM game_releases WHERE notes_id IS NOT NULL;
```

The [publisher](rust/server/src/native/releases.rs) uses the first catalog ID verbatim and prefixes all subsequent IDs with `change:` in storage. Keep the bare IDs in the JSON. Filter out published IDs first. Among the remaining entries, hide every ID listed in a pending `supersedes`. Review the visible bullets together in catalog order. Use those visible IDs when combining the remaining notes.

From the repository root, run `python3 -B game/deploy/check_release_notes.py` to check the list against Git history. In `game/`, run `npm run check` to check translations. Local builds preview the last entry without publishing it.

The [production workflow](../.github/workflows/production.yml) stamps each image with its run number and commit. When the first numbered replica binds its socket, it records the build and its unpublished entries in one transaction before passing readiness. A single visible entry uses its own title. Multiple visible entries appear under **Highlights** in file order. If builds 193–195 never start serving, build 196 includes all their pending entries. No manual carryover is needed.

Restarts keep the recorded entry and its original timestamp. Rebuilding the same changes adds only a build stamp. Publication records the first serving replica, so a later rollout failure can still leave an entry.

On connect or reconnect the game socket reports its own build and up to seven earlier builds. If the entire window contains only maintenance builds, the latest earlier highlights take the oldest slot. During a rollout or rollback the history can differ between replicas.

#### Writing What’s new

What would a returning player want to try, need to do differently or be glad to know works again? If there’s no concrete answer, skip the entry. Minor layout adjustments, routine translation edits and maintenance can stay in the commit message.

- Group related work into one entry. Start with one short bullet about the main change. Add another only for a distinct outcome worth announcing.
- Name the mode, screen or situation when it matters. Say what’s new or what went wrong and is now fixed. Keep the claim within the scope of the change.
- Use familiar game terms. Name a card when its own behavior changed, or a button when players need to find it. Leave out incidental examples, test steps, implementation details and vague claims like “improved gameplay.”
- Read the bullets alongside recent entries under **Highlights**, without their titles. Cut repetition and anything that needs the title or a previous bullet to make sense.

A tutorial update could use a single bullet like “In Learn to play, you can now try familiar moves on your own and ask for a hint.” A second bullet like “Choose which parts of Tithe to break and see what each choice costs” describes one exercise and sounds like a change to the card. Leave it out.

For a mobile layout adjustment, skip a note about click counters lining up. If the change makes a previously hidden control usable, say which control players can now reach and on which screens.

## PostgreSQL and backups

The local launcher needs the PostgreSQL command-line tools on the path and a regular Unix user. It uses peer authentication and a private Unix socket. The game connects as a non-superuser. The database keeps running after the game stops. Run `./postgres status` or `./postgres stop` inside `game`. Alternatively set `DATABASE_URL` to a dedicated PostgreSQL database where the game can create tables. `TEST_DATABASE_URL` can point tests at a separate database with permission to create temporary schemas. Standalone play takes an exclusive lock on the game schema.

All stored matches require [v3 storage](REPLAY.md#what-ships-today). For a pre-v3 backup, [convert an isolated restored copy with release 183](REPLAY.md#upgrading-stored-recordings) before starting this build. For backups preceding the message migration, [convert the v3 recordings with release 197](REPLAY.md#migrating-v3-messages). Run the [save check for the restored database’s format](REPLAY.md#checking-an-update) to verify active games and playable rewind targets.

For a private backup of the launcher-managed cluster, use the following commands inside `game`. Keep a protected copy of the dump on a separate disk, outside `public`. It includes private hands, chat, hashed credentials and the state of recovery keys at backup time.

```sh
umask 077
./postgres run pg_dump -Fc --exclude-table-data=public.sessions \
  --exclude-table-data=public.join_push_devices \
  --exclude-table-data=public.join_push_deliveries \
  --exclude-table-data=public.email_verifications -f "netrunner-$(date +%Y%m%d-%H%M%S).dump"
```

Push devices reference sessions and queued deliveries reference devices. Omit all three sets of rows together. Keep the table definitions, push keys and choice signing key with the games. For an older archive that omitted sessions alone, use `pg_restore -l` and exclude only the two dependent push tables’ `TABLE DATA` entries from the list passed to `pg_restore -L`. Check the restore on an isolated database.

Restore to an empty database with `pg_restore --single-transaction --no-owner --dbname="$DATABASE_URL" backup.dump` before launching. Players sign in again and request fresh verification links. Rotate `GOOGLE_COOKIE_SECRET` before serving a restored database to invalidate outstanding Google proofs. A restored password or recovery key may predate a change. Accounts and guest ownership also revert to the backup date.

## Hosting

The game only binds to loopback. `PORT` changes the HTTP port. For access from another computer, follow the [hosting and security guide](SECURITY.md). Configure a local HTTPS proxy and `PUBLIC_ORIGIN`. Public sign-up is closed by default. Direct HTTP on the LAN is disabled.

Passwords use salted [scrypt](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html#scrypt). Recovery keys and random session tokens are stored as hashes. Session cookies are HttpOnly, SameSite Strict and Secure on HTTPS. Sign-in and recovery attempt limits are shared across game processes in PostgreSQL. The host can access the database. Operators manage backups, monitoring, moderation and account recovery.

## Admin dashboard

Existing and new accounts start as players. After an operator [grants admin access](SECURITY.md#admin-access), refresh the game and choose **Admin** on Home or open `/admin`.

- **Reports** shows open and closed reports. Search by receipt, text, player, screen or match. Filter for reports with or without a match and sort by submission date. **Reported move** opens the linked board with both sides visible. The bug icon above the timeline jumps back to that move. **Watch live** follows the current game. Closing a report keeps it in **Closed**.
- **Replays** includes saved solo, guest and multiplayer games, even when replay sharing is off. Inspect both hands, facedown cards, deck order and the match log. Filter by game type and status, then sort by start time or latest activity. Use **Flip board** to change ends.
- **Live games** puts the most recently active games first, including private games with spectating off. Filter by game type or activity in the last 15 minutes. The clock shows time since the deal, a move, an applied rewind or a seated chat message during play. Older games without an activity time use their start time. The online count shows signed-in players connected to Trace Seven, even if they’re on another screen. Guest games have no presence indicator. **Watch live** is read-only and silent. It leaves the spectator count, roster and chat alone.
- **Users** lists accounts by join date or name. Filter by role. Open **History** or select a player name in a report or game to see that account’s games. Finished results can remain after replay expiry.

PostgreSQL applies the search, filters and sort before selecting 20 results per page. Use the arrows or select the page number to jump. **Reset filters** restores the defaults. Searches and selections stay in the URL fragment. **All users** returns to the same filtered page after you inspect a player’s history. Hover, focus or tap the info button beside a game list’s heading for viewing details.

At the top of the first **Live games** page, the list refreshes every minute while visible. It pauses when you scroll down, focus a result or hover over a result button. The refresh button shows the last update time. Elsewhere, new entries wait until you refresh or change filters. New activity can move existing games between pages. Closed reports, ended games and expired recordings can still leave the list. If the last page empties, you land on the last remaining page.

## Public Kubernetes deployment

### Media storage

[Cloud Connector](https://developers.cloudflare.com/rules/cloud-connector/) routes `/static/` on both game domains to the `trace7-public-assets` R2 bucket. Each zone has its own R2 custom hostname. A request for `/static/<sha256>.<ext>` reads that same key in the bucket through the CDN, without a Worker invocation. The HTML shell, web manifest, accounts and gameplay WebSockets go through Cloudflare Tunnel to DigitalOcean. Local play uses files in the checkout.

To add artwork, register its logical path in [scene sources](ui/art/sources.ts) or the [public inventory](deploy/media-paths.mjs). Use the resolved URL for every layer, including SVG images and previews. Keep card identity, form and layout independent of that URL. A staged browser build fails if the inventory and export differ. The media stage needs only the source files listed in the [Dockerfile](deploy/Dockerfile).

The [serving diagram and route counts](SERVING.md) show how the browser, CDN, game and database fit together. The [media export](deploy/stage-media.mjs) lists only files the game serves, including the static Heist faces and font licenses. CI keeps the full media manifest in the handoff. The production image carries its SHA-256 and a read-only redirect index. The publisher verifies the handoff, adds the image’s JS and CSS, and records the combined manifest in the private `trace7-browser-bundles` bucket. The public bucket contains only the fingerprinted file bodies. Drafts, release records and credentials stay private.

CI uploads missing files and checks the candidate through both public domains before changing Kubernetes release intent. Files used by the live release or a pending deployment stay in the public bucket regardless of age. When a file becomes unused, CI verifies a private copy under `retired/media/native-static/files/` before removing the public object. R2 expires that copy after 30 days. A fresh browser-cache entry can outlive the public object. For a manual audit, take `media-manifest.json` from that run’s CI handoff. Compare its SHA-256 with `media-manifest.sha256` from the digest-pinned release image. From the repository root, run `python3 -B game/deploy/check_public_media.py path/to/media-manifest.json` to sample public media and verify the live HTML and both bundles.

The [recovery workflow](../.github/workflows/media-recovery.yml) reconciles assets after failed, cancelled or timed-out releases. It uses the same deployment lock and checks live intent before archiving unused files. A retained container image alone does not guarantee its media is available. To restore an earlier game, publish and verify its assets through the release pipeline before directing players to it.

The normal and recovery media jobs request a 50-minute archive budget inside a 55-minute job. This leaves five minutes for startup and shutdown during large asset replacements. Only the media steps opt in. Older workflow attempts retain the runner’s 32-minute default. If a job stops partway through, the next reconciliation checks the remaining public files against the protected releases and verifies each archived copy before removing its public copy.

### Search and public guides

The [browser build](build.mjs) renders the [connecting screen](ui/entryPages.ts) and three [public guides](ui/publicGuides/page.ts) into HTML. Home and game bookmarks keep the title **Trace Seven**. Each guide uses its heading and the game name for the page title, and its introduction for the description. Its text and links work without JavaScript. The [translation script](ui/guideLanguage.ts) localizes the page and its metadata using the same language preference as the game. The guides have their own stylesheet and need no game bundle or lobby connection. The [guide copy](ui/publicGuides/copy.ts) stays out of the game’s language packs.

The homepage opens directly into the game. The introduction and guide links stay available while connecting and downloading the first language. The connected menu replaces them when ready. Game bookmarks skip the introduction.

The server advertises only the homepage and guides in `/sitemap.xml`, referenced from `/robots.txt`. It uses `PUBLIC_ORIGIN` for canonical links and sitemap URLs, or the validated local origin in development. After publishing, check [the public sitemap](https://traceseven.net/sitemap.xml) and inspect the homepage and a guide in [Google Search Console](https://search.google.com/search-console). The rendered page should contain the heading and links even without the lobby connection.

### Release workflow

The GitHub repository is [PenguinToast/trace-seven](https://github.com/PenguinToast/trace-seven). The runner configuration and release checks in the home infrastructure project must use the same repository name. The runner labels and container registry paths still use `netrunner`.

The production game is served directly at [traceseven.net](https://traceseven.net/) and [netrunner.penguintoast.net](https://netrunner.penguintoast.net/). Both connect to the same game and PostgreSQL database in DigitalOcean. The branded aliases `trace7.net`, `www.trace7.net` and `www.traceseven.net` redirect to the primary address, `traceseven.net`, preserving the path and query string. The home infrastructure Terraform project defines the cluster, network, storage, release controller and workloads. The public connector reaches the game through its in-cluster proxy.

The [production workflow](../.github/workflows/production.yml) runs on pushes to `main` that touch its listed inputs. Markdown under `game/` and the monitoring directory are excluded. A manual run on `main` can also rebuild. Deployment requires `TRACE7_DEPLOY_ENABLED=true` and a run without `mirror_only`. On the home mini PC, the repository-specific `netrunner-build-k3s` runner builds and tests the image and publishes it to GHCR. The protected deployment job runs on `netrunner-k3s`. It [mirrors the complete image](deploy/mirror_release.py) into the private DigitalOcean registry and checks the destination manifest against the tested digest before requesting a Kubernetes rollout. Its log reports the time spent preparing Skopeo, copying the image, and verifying the digest. DOKS has its own read-only registry credential.

Configure the `trace7-production` GitHub Environment for the protected main branch. Set `TRACE7_IMAGE_REPOSITORY` to `registry.digitalocean.com/trace-seven-production/netrunner` and store the registry writer's Docker config JSON in `TRACE7_REGISTRY_DOCKER_CONFIG`. The deploy job reads GHCR with its job token. It receives `TRACE7_API_SERVER` and `TRACE7_CA_PEM` as variables. The protected `TRACE7_ISSUER_TOKEN` secret holds the dedicated Kubernetes issuer credential. Its only write permission is requesting a short-lived token for the release service account. An operator can revoke it by removing its Kubernetes token Secret or RoleBinding.

The protected environment has separate credentials for the public asset bucket (`TRACE7_STATIC_ACCESS_KEY_ID`, `TRACE7_STATIC_SECRET_ACCESS_KEY`) and the private release records and archive (`TRACE7_BUNDLES_ACCESS_KEY_ID`, `TRACE7_BUNDLES_SECRET_ACCESS_KEY`). The game pods receive neither. CI reads the page, script and stylesheet from the digest-pinned image and checks their hashes and subresource integrity before publication.

The build job keeps the deploy runner’s Linux/amd64 Skopeo image in the game’s GHCR package under `ci-skopeo-<manifest hash>`. On first use of an approved digest it copies that exact manifest from Quay and verifies it in GHCR. Subsequent builds verify the retained tag, and deploys pull from GHCR by digest. Keep the tag when cleaning the package. To update Skopeo, set `SKOPEO_DIGEST` in `deploy/mirror_release.py` to the official Linux/amd64 manifest for the new version and update its version comment.

Each mirror has a `sha256-<hex>` tag. Set `TRACE7_DEPLOY_ENABLED=true` to mirror and deploy normal pushes. A manual `mirror_only` run can stage a tested image without selecting it for production. During recovery, the infrastructure operator uses the most recent production Ready receipt and verifies its exact digest in DigitalOcean before creating the game and schema-init containers. Public traffic can resume after the chosen release and its static assets pass verification. GHCR retains the original releases.

The deploy job records the candidate run, commit and image digest as pending in the private `trace7-browser-bundles` bucket at `recovery/latest-ready.json` before updating cluster intent. The separate `record-ready` job rechecks the selected run and both image digests on the available game replica, finalizes the receipt and reads it back. Older retries cannot overwrite a newer release. A pending receipt pauses automatic recovery when the previous cluster is unavailable. If only the finalizer failed, rerunning the failed jobs can complete the receipt without rebuilding or redeploying.

DigitalOcean can make the registry read-only during garbage collection. If a destination write explicitly reports that condition or registry maintenance, the mirror waits 30 seconds before retrying the same digest. All copy attempts share a five-minute deadline. A generic access denial or quota error stops the copy. If cleanup lasts longer, rerun the failed deployment job after the registry accepts writes again. Kubernetes promotion requires a successful destination digest check. [DigitalOcean registry cleanup](https://docs.digitalocean.com/products/container-registry/how-to/clean-up-container-registry/)

The [release client](deploy/push_release.py) exchanges the issuer credential for a ten-minute namespace token. It updates the single `trace7-release-intent` ConfigMap with the digest and workflow run number using the current resource version. A retried run can confirm the same digest, and a newer run takes precedence. The release controller applies that digest to the game and its schema init container. CI reports readiness once the controller has applied the requested run and Kubernetes reports one updated, Ready and available replica.

### Production monitoring

The home mini runs Prometheus and hosts the **Trace Seven** folder in Grafana. Start with Service health or open a dashboard directly on the tailnet. The links between dashboards keep the time range. Each dashboard has its own filters.

| Dashboard | Definition | Coverage |
| --- | --- | --- |
| [Service health](https://grafana.home.penguintoast.net/d/trace7-overview) | [overview.json](monitoring/dashboards/overview.json) | Public and guest probes, serving release, command and queue p95, HTTP, WebSocket connections, container resources and long-term trends |
| [Commands and recovery](https://grafana.home.penguintoast.net/d/trace7-commands) | [commands.json](monitoring/dashboards/commands.json) | Latency and sample counts by operation, queue occupancy, failures and save recovery by release |
| [Trace delivery](https://grafana.home.penguintoast.net/d/trace7-traces) | [traces.json](monitoring/dashboards/traces.json) | Oldest pending batch, budget waits, accepted spans, game export issues and delivery losses |
| [PostgreSQL](https://grafana.home.penguintoast.net/d/trace7-postgres) | [postgres.json](monitoring/dashboards/postgres.json) | File growth by table, estimated live and reusable space, dead rows, disk headroom, probe freshness and verified backups |
| [Gameplay and AI](https://grafana.home.penguintoast.net/d/trace7-game) | [game.json](monitoring/dashboards/game.json) | Activity, match outcomes, faction matchups, AI wins by side and difficulty, decision time and AI failures |

Edit these JSON files to change a panel or its Prometheus query. Preserve each dashboard's `uid` so bookmarks keep working. The raw and long-term Prometheus datasource UIDs are `trace7-prometheus` and `trace7-prometheus-longterm`.

From the repository root, run `python3 -B game/monitoring/publish_dashboards.py check` before committing. Pull requests validate the definitions. When changes reach `main`, the home runner publishes the complete dashboard directory and verifies it in Grafana's **Trace Seven** folder. Add, split or remove dashboards by editing that directory. To restore an earlier dashboard, revert its JSON change in Git. [Dashboard publishing guide](monitoring/README.md#refactor-the-dashboards) · [Dashboard workflow](../.github/workflows/dashboards.yml)

The public HTTPS probe checks whether the game accepts traffic. The guest probe obtains a temporary guest cookie, connects over WebSocket, and reads the serving release. It closes the connection after the hello reply, without creating an account or starting a match.

For the [native Rust server](rust/README.md#native-server), include the `native-metrics` Cargo feature when building the server to enable the following exporters. The `native-runtime` image target includes this feature.

Set `OTEL_EXPORTER_OTLP_METRICS_ENDPOINT` to the collector's full `/v1/metrics` URL to enable game instrumentation. The game sends cumulative metrics over OTLP/HTTP to a collector inside the DigitalOcean cluster. In Kubernetes, set `POD_UID` from `metadata.uid` to distinguish overlapping replicas and `OTEL_RESOURCE_ATTRIBUTES=deployment.environment.name=production` to identify the environment. The existing `GAME_RELEASE_NUMBER` identifies the revision. Metrics stay disabled when the metrics endpoint is unset.

Set `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT` separately to the complete OTLP/HTTP URL including the trace path. The game sends bounded batches of OTLP JSON for sampled requests with a valid production resource identity. Export happens outside the game queue. See [request traces in Grafana](monitoring/README.md#request-traces-in-grafana) for sampling, privacy and verification.

Use [failure diagnostics in Tempo](monitoring/README.md#reproducing-a-failure) to match a failed command to the serving release, owner, saved position and stack frames. Treat trace links as private. Metrics and successful requests omit these identifiers.

The game records HTTP duration by route group and status class. The separate `trace7_http_requests_total` counter also includes the method. WebSocket measurements cover open connections, queue wait and command duration by operation or by category and outcome. Use the queue histogram to distinguish a slow command from time spent waiting behind earlier work. To investigate spikes, compare the [per-operation counts, latency and archive work](monitoring/README.md#websocket-commands-by-operation) for the same release and five-minute window. The socket gauge counts connections, so a player with two tabs can appear twice. Metrics use fixed categories and omit player identifiers, request URLs, OAuth parameters and command contents.

Match activity counts after the database commits. Balance panels count only the first result and separate concessions from played outcomes. AI and restore attempts include work that never commits. Timings for AI decisions exclude scripted choices and animation delays. See the [monitoring guide](monitoring/README.md) for panel definitions, sampling limits and rollout checks.

Home Prometheus initiates the scrape through the firewalled DOKS API using a dedicated read-only identity for the collector's metrics Service. New `trace7_` game metrics can reuse existing labels without infrastructure changes. Register new label names once in the collector’s `transform/labels` list in the [home infrastructure project](https://github.com/PenguinToast/penguintoast-infrastructure/blob/main/infrastructure/trace7/monitoring.md#where-samples-come-from). A successful scrape can still omit filtered series.

### Registry retention

The deployment step's `Trace Seven release: ready` receipt identifies the image serving production. The [production workflow](../.github/workflows/production.yml) then checks the serving image and the last distinct release that reached Ready, including their platform and attestation manifests. The home runner also protects pending releases and verifies that GHCR holds a recoverable copy of each image it prunes.

If DigitalOcean accepts a deletion and its catalog still lists the manifest, the job can finish with `cleanup-pending` in its summary. Static asset retention can proceed once the worker verifies the serving release. The next production cleanup rechecks the catalog and protected images. Children stay in the registry while a listed parent references them. DigitalOcean's automatic garbage collection reclaims unreferenced layers separately, so the storage meter can lag behind completed cleanup. Authorization failures, conflicting release evidence and unsafe deletions still fail CI. An older retry can report `superseded` once a newer release is verified.

Registry cleanup runs after deployment in the branch-protected `trace7-registry-retention` environment. Configure `TRACE7_API_SERVER` and `TRACE7_CA_PEM` there, along with the read-only Kubernetes observer secret `TRACE7_RETENTION_OBSERVER_TOKEN` and the DigitalOcean registry maintenance secret `TRACE7_REGISTRY_RETENTION_TOKEN`. The latter can delete registry data. The job's GitHub token reads Actions, repository contents and packages to verify release history and source images.

### Building and running the production image

Each build job gets a fresh sparse checkout and Docker daemon. CI fetches the commit history and explicitly requests each historical version of the release notes by its Git object ID. This keeps the append-only check independent of which files the checkout already has.

The Docker build includes only the benchmark helpers and fixtures imported by the AI tests and log audit. Run `npm run check` in a full checkout to also type-check the standalone benchmarks in [tsconfig.json](tsconfig.json). The production image excludes the benchmark directory.

The release checkout omits translations, historical HD scans, voice clips, Heist art, the face archive and library art objects. Before building, [checkout_media.py](deploy/checkout_media.py) reads the exact paths and Git blob IDs from the release commit. It verifies each cached file before copying it, fetches missing or damaged blobs together from Git and removes obsolete objects from the cache. Keep the workflow's sparse rules and the script's directory list in sync. The release log reports reuse, downloads and elapsed time.

Only the build runner mounts the separate 6 GiB SSD volume at `TRACE7_MEDIA_CACHE`. It stores raw files by Git blob ID. Losing it or running without the mount costs a cold download. The Git checkout, credentials, Docker daemon and deployment runner remain separate. Media export still verifies the release fingerprints.

The named Buildx builder, `trace7-ssd`, reuses BuildKit state on the mini PC’s SSD across jobs. The home infrastructure project configures cache garbage collection and pins the BuildKit image. CI pushes the tested runtime image to GHCR and skips exporting a second copy of its layers to the Actions cache. Losing the SSD cache requires a cold build and verification of every face. CI never writes a complete tree of expanded SVGs. The lockfile keys the dependency layer.

The [Dockerfile](deploy/Dockerfile) shares fixtures between the log audit and the browser build. Each stage adds its own test inputs. The packaging check follows imports at each step. Offline media and recovery tests use the unstamped reference files. The final reference image checks its version against the stamped manifest before the database and handoff tests. The disposable Node test container shares compiled modules across its workers and discards them on exit. The Rust image keeps the stamped manifest in a separate layer so a new commit can reuse unchanged browser files on the game worker.

The integration build and image publication each have a 15-minute limit. To diagnose a stall, open **Monitor the integration build** or **Monitor image publication** in Actions. Each monitor checks the builder’s loopback-only profiler and records resource usage at startup. At 12 and 14 minutes it logs grouped Go stacks, CPU, memory, disk and network I/O, process count and free space where available. Compare the two samples with the last build log line. The workflow stops each monitor when the corresponding step finishes. A probe failure cannot fail the release. If publication times out, check the registry before retrying because the image push may already have finished.

CI derives an ordered list of paths from the browser sources. If the list, mounted media, exporter and base image are unchanged, BuildKit reuses the manifest and index. When a file changes, the exporter hashes the tracked files, compressed printing records and referenced images. Only new or changed printings need their SVGs reconstructed and checked against the SHA-256 pinned in each record. The browser build checks the manifest against its catalog and verifies the thumbnail and full-size pairs.

The SSD keeps each verified SVG's length and ETag by printing digest and path in a disposable BuildKit cache mount. The exporter authenticates the cache with HMAC-SHA-256 using a random key from the intermediate decoder layer. A cache miss, damaged cache or new decoder forces fresh verification. A stale source digest fails the build. Only the current catalog's records are kept, and no cache or key goes into the release. Run `node --test deploy/test-stage-media.mjs` in `game/` to exercise reuse, invalidation and corruption checks offline.

The [offline file tests](tests/media/files.test.ts) run on Node and Bun with networking disabled and all sources mounted read-only. The test client stages each requested object in RAM, checks its size and SHA-256 against the manifest and calls the reference server over loopback. New requests need no fixture list. The `integration-ci` image carries the manifest without media bodies. The explicit `integration` target writes the complete object tree for a playable offline reference image.

For deployments, the protected runner lists public R2 fingerprints and passes only keys to the build runner. [Buildx Bake](deploy/ci.hcl) loads the integration and release images and exports the [handoff](deploy/media_handoff.py) directly to the runner. The handoff includes the manifest and source/ETag index. If generated files are missing, one decoder streams them in scan order. The packer checks their lengths, SHA-256 digests and ETags while writing the XZ tar archive. A warm handoff starts no decoder. Inventory changes affect only the handoff. CI uploads it after the tests pass. Mirror-only and build-only runs skip the inventory and handoff. Only local and packed servers load the full JSON manifest. The production server resolves named URLs on demand from `media-redirects.sqlite`.

[Publisher limits](deploy/media_limits.py) cover 200,000 routes including aliases and both bundles, 32 MiB per metadata file and three non-overlapping public catalogs. Listing and inventory bounds scale with the route limit. CI warns at 80% of manifest, route or projected public capacity. Review these limits with the separate retention worker before adding a large set or language.

The [publisher](deploy/publish_media.py) checks the SHA-256 of the raw handoff manifest against `media-manifest.sha256` in the digest-pinned image, adds the browser bundles and checks the combined manifest with the runner’s mounted retention parser before mirroring or writing release records. Update the infrastructure project’s native retention and recovery tools first if the parser rejects the release. The protected runner checks R2 again. Only previously admitted objects with matching size and ETag skip SHA-256 readback. If a skipped generated object disappears, rerun **all jobs** to refresh the inventory. Missing source files come from a sparse checkout of the release commit. Both archive passes stream from disk, first verifying the complete delta before registration and then feeding at most 12 concurrent uploads. Every upload gets a SHA-256 readback, and a final inventory must match before cutover.

CI keeps the TypeScript reference tests in `integration-ci` and tests the Rust `runtime` image separately. It initializes a clean PostgreSQL database, upgrades the disposable reference schema and starts two release replicas with a restricted login. An [external Node probe](deploy/check-native.mjs) checks browser policy, media redirects and a guest game reopened on the second replica. CI reruns the initializer while both replicas serve. Successful builds publish `ghcr.io/penguintoast/netrunner:sha-<full-commit>`.

Build the production image from the **repository root** with `docker buildx build --load -f game/deploy/Dockerfile --target runtime -t netrunner:local .`. The image starts `/usr/local/bin/trace7-server` in `/srv/netrunner/game` as UID 1000. It listens on loopback port 4310 and expects a same-pod reverse proxy for HTTPS and WebSocket traffic. Production sets `PUBLIC_ORIGIN=https://traceseven.net`, `PUBLIC_ORIGIN_ALIASES=https://netrunner.penguintoast.net` and `PUBLIC_REGISTRATION=1`.

The same digest also gets a GHCR `main-<workflow-run-number>-<commit>` tag. Retrying an older run keeps its original number.

The Deployment normally runs one game pod. During a rolling update Kubernetes starts one extra pod and waits for it to serve before retiring the incumbent. With `GAME_MULTI_ACTIVE=1`, each pod handles HTTP and WebSocket connections from its own loopback proxy and runs game logic itself. Game pods can run on different nodes with access to the same PostgreSQL Service. They need no game volume, direct network connection to each other or sticky sessions. PostgreSQL runs in a separate StatefulSet with its own persistent volume.

Transactions lock the affected match or room. Each write and its retry receipt commit together. Keep the most recent 512 receipts per seat for about an hour. The browser resends the original request and connection ID after a disconnect. A replacement pod returns the committed result or attempts [guarded recovery](SECURITY.md#retry-ledger) for an interrupted start or board action. PostgreSQL notifies the other pods after commit. Each sends updated views only to the appropriate seats. When a pod retires, it drains accepted work and asks browsers to reconnect with their original request IDs. Each serving replica holds a shared maintenance lock, so imports and incompatible migrations require stopping all replicas first.

During a PostgreSQL restart or planned switchover, route the database Service to the single writable primary. [Startup and initialization](rust/database/src/native.rs) allow up to 90 seconds to find the writable primary. Additional connections use a five-second deadline. Temporary connection failures and read-only primaries trigger bounded retries. Authentication, permissions and migration failures stop startup. The server starts accepting traffic after acquiring its locks, subscriptions and serving release.

If a live session loses its locks or subscriptions, the game asks browsers to reconnect and exits. Kubernetes starts a fresh process. Run `./play` again for a standalone local game. Never retry a transaction automatically after losing the commit acknowledgement. Check the original receipt as above. During a planned switchover, stop writes on the old primary and confirm all committed WAL has reached the standby before promoting it. Changing the Service alone leaves established connections open.

The [schema init container](rust/database/src/bin/trace7-init.rs) takes the owner's `DATABASE_URL` and the existing runtime login name in `GAME_RUNTIME_ROLE`. Give the game container the restricted login's own `DATABASE_URL`. A current schema can be checked while the incumbent serves. The first migration from an unversioned installation requires stopping the old writer.

Migration 26 adds [separate storage](rust/database/native.sql) for Rust rooms, matches and steps. It preserves the original tables, migration checksums and signing key. **Schema installation does not transfer active games.** Before switching servers, take a backup, drain writers and check [existing live games](rust/README.md#existing-live-games) on an isolated local restore. Plan for any games the importer rejects. Keep the two writers from serving the same game independently.

The [migration registry](rust/database/src/native/schema/sql.rs) applies online migration 9 for the replay sharing preference and migration 10 for [admin access and reported positions](SECURITY.md#admin-access). Existing accounts with no preference share automatically at the end of their next multiplayer game.

Online migration 15 adds an optional `accounts.timing_defaults` column. Each Timing change updates just that setting for its side in the same transaction as the match. The opening position records both seats’ settings so restoring a match never requires a live account lookup. Older matches keep their recorded choices. New matches start on Smart until the player changes a setting.

Online migration 16 adds `sessions.signed_in_at`. A valid 30-day login keeps its original sign-in time when it first renews. Before rolling back to a build that infers sign-in time from expiry, revoke sessions with a non-null `signed_in_at` after draining the newer replicas. Otherwise the older build can mistake a 90-day login for a fresh sign-in when 30 days remain.

Online migration 20 adds `accounts.room_defaults`. Room creation saves the host’s choices in the same transaction. Existing accounts start without saved choices, and existing rooms keep their access settings.

Use the image's default command for the game container. In the external Deployment, change the **schema init container** command and clear its old arguments together with the image change. The Rust image contains neither Bun nor Node.

```yaml
command: ["/usr/local/bin/trace7-init"]
args: []
```

Keep the working directory and role separation unchanged. Rehearse the upgrade and restore procedure before switching traffic. An earlier TypeScript image cannot resume Rust matches. A rollback requires a build that can read the current saves or a coordinated database restore that accounts for newer writes. See the [deployment prerequisites](deploy/README.md#deployment-prerequisites) and [WebSocket limits](SECURITY.md#server-runtime).
