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

Run `./play` from the repository root for the [Rust server and rules engine](rust/README.md#local-play). For incremental builds use `TRACE7_BACKEND=native-dev ./play`. Open [the local game](http://127.0.0.1:4310). Stop it with Ctrl+C. Install current stable Rust, SQLite development headers, PostgreSQL, Node 22.13+ and npm 10+. The launcher installs missing build dependencies from the configured npm registry. Install Python 3.10+ and set up [private source access](ASSETS.md) before the first launch. Fonts ship in Git. The launcher restores pinned originals when the lock changes. It starts a private PostgreSQL cluster inside `game/.postgres` when `DATABASE_URL` is unset.

Rust handles HTTP, WebSockets, gameplay and database access. Node builds the browser and runs the TypeScript reference tests. See the [server capabilities and recovery limits](rust/README.md#native-server).

The launcher builds missing files and rebuilds when the asset lock changes. After editing browser code, translations or artwork, run `npm run build` in `game/` and restart the local game. To reinstall dependencies, build the browser and run the full local checks, use the following commands in `game/` with `DATABASE_URL` and `TEST_DATABASE_URL` unset.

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

Start from a similar working action in the [Rust backend](rust/README.md). Follow it from the rules to the seat’s view, through the browser control and back to a saved answer. Extend that path when a case is missing. [Native probes](rust/MANUAL.md) check both seats and authenticated reopening. The older TypeScript interpreter still runs build-time ruling assertions. Keep it out of the native probes and the browser.

1. **Decisions and recovery.** Put costs and eligibility in [the rules](rust/rules/src), and build prompts from [legal actions](rust/rules/src/turns.rs). Keep [choice identities](rust/DECISIONS.md) independent of captions, menu order and locale. Store the rule facts needed to resume. Reopen the choice with the [saved pool and format](REPLAY.md#pinned-rules-and-public-formats). Check both accepting and declining after a restart.
2. **Visibility and attribution.** Use the [seat observation](rust/rules/src/observation/board.rs) for players, hints and bots. Preserve copy handles and cause links through nested effects, including a source that trashes itself. Derive [log text and receipts](REPLAY.md#tracing-an-outcome) from those facts. Check what the opponent and spectator can deduce.
3. **Board controls.** Use [shared controls](engine/cards/README.md#shared-board-controls) for [amounts](ui/table/amountOffers.ts), [splits](ui/table/splitOffers.ts) and [repeated actions](ui/table/repeatAction.ts). Resolve the encountered ice through [runIce](decisionLabels.ts) and visible cards through [board references](ui/table/boardReferences.ts). Show the normal action with its localized reason via [DisabledButton](ui/DisabledButton.tsx) or [UnavailableButton](ui/cards/Unavailable.tsx).
4. **Language.** Keep structured messages until rendering. Pass the public card ID and face to `language.title`, preserve `LocalizedTitle` through helpers and use `cardLabel` for native text. Include accessible names, hover text, disabled reasons and log details. Follow [the terminology guide](TERMINOLOGY.md) and [translation checks](#card-translations). Switch languages with the same prompt open and check a translated name shared by two cards.
5. **Performance.** Keep [optional work off the opening board](COLD_LOAD.md#keep-optional-work-off-the-opening-board). Share small helpers without importing a whole screen. Preserve component identity, limit subscriptions to changing data and [keep encounter controls in place](ui/table/MOTION.md#keep-encounter-controls-in-place). Check rapid input, interruption and reduced motion. Compare measured requests, timings and layout work on the same scenario.

Choose the [checks for the affected paths](CHECKS.md). Investigate changed audit results before updating reviewed evidence. Record the measured difference and any gaps.

## Where to make changes

| Area | Start here |
| --- | --- |
| Match and turns | [Manual match](rust/live/src/manual.rs) tracks the seated game. [Turns](rust/rules/src/turns.rs) owns priority and legal actions. |
| Card effects | [Card definitions](rust/cards/src) describe behavior. [Effects](rust/rules/src/effects.rs) and [triggers](rust/rules/src/triggers.rs) resolve it. Use the [card review](rust/CARD-REVIEW.md) to trace specific cases. |
| Installs and costs | [Install planning](rust/rules/src/install_plan.rs) quotes selections. [Payments](rust/rules/src/pay.rs) applies the same source restrictions to automatic and manual funding. [Account selection](rust/rules/src/pay/accounts.rs) ranks eligible sources. |
| Runs | [Run phases](rust/rules/src/run.rs) handle approaches, encounters and movement. [Access](rust/rules/src/access.rs) handles breaches, steals and trash options. |
| Encounter controls | [runIce](decisionLabels.ts) finds the public encounter copy, including hosted ice and the temporary face on access. Use the [subroutine picker](ui/table/Subroutines.tsx) and [encounter target](ui/table/runTether.ts) for all three locations. |
| Hosting and persistent effects | [Hosting](HOSTING_AUDIT.md) uses the same [attachment controls](ui/table/HostedCards.tsx) in the rig and server roots. [ActivePlayPlate](ui/table/ActivePlayPlate.tsx) shows public Currents and Lockdowns. Both open the card details without disturbing a pending decision. |
| Smart pauses | [Priority](rust/rules/src/priority.rs) and [automation](rust/rules/src/priority/automation.rs) choose among legal offers. The server filters [timing](rust/server/src/native/matches/timing.rs) for each seat. |
| Hidden information | [Visibility](rust/rules/src/visibility.rs) and [observations](rust/rules/src/observation) control seat knowledge. [Server grants](rust/server/src/native/matches/grants.rs) govern access to seats and history. |
| AI and hints | [Policy](rust/ai/src/lib.rs), [seat hints](rust/server/src/native/matches/hints.rs) and [bot comparisons](rust/AI.md) |
| Server requests | [Commands](rust/server/src/native/commands.rs) dispatches authorized requests to [matches](rust/server/src/native/matches.rs) and [rooms](rust/server/src/native/rooms.rs). The [peer](rust/server/src/native/peer.rs) delivers private boards and receipts. |
| Recovery and accounts | [Match storage](rust/server/src/native/matches/store.rs) and [checkpoints](rust/live/src/checkpoint.rs) preserve resumable games. [Accounts](rust/server/src/native/account.rs) authenticates sessions and manages guest claims. [Database initialization](rust/database/src/native/schema.rs) owns schema changes and runtime grants. |
| Archive reads | [Timeline](rust/server/src/native/matches/timeline.rs) resolves ancestry. [Recordings](rust/server/src/native/recordings.rs) authenticates historical data. [Historical views](rust/server/src/native/matches/legacy.rs) preserve each viewer’s permissions. |
| Game outcomes | The engine records a [win condition](outcomes.ts) separately from the caption. Use the condition for progression, AI evaluation, stats and match controls. Older journals and replays are decoded by the same helper. |
| Action and outcome links | See [Tracing an outcome](REPLAY.md#tracing-an-outcome). A public card play, ability or fired subroutine has an opaque action key and its original copy handle. Events, payments and winning results keep that action through nested effects, self-trash and recovery. Dependent receipts identify the specific event that caused them. The server evaluates [achievements](achievements.ts) from fresh public outcomes and keeps progress by revision. Each viewer’s event count advances only on observations visible to them. Captions have a separate count and retention window. |
| Board feedback | Connect payments to plays by the disclosed card ID and payouts to installed copies by their public slot. See [per-player events](engine/transcript.ts), [event windows](engine/eventWindow.ts) and [visible board changes](ui/table/boardChanges.ts) |
| Identity headers | [Masthead](ui/table/IdentityMasthead.tsx) chooses the longest wording that fits. Add [reminders](ui/table/identityReminders.ts) for each public face in catalog order. Write each short and wide line as a standalone reminder. When an ability already has a button, the owner variants can cover a second ability or a restriction instead of repeating the button. [Coverage](tests/ui/identityReminders.test.ts) checks face changes and secret campuses. |
| Recorded decisions | [Decision ownership](rust/DECISIONS.md), [offers](rust/rules/src/observation/offers.rs) and [saved branches](rust/server/src/native/matches/timeline/storage.rs) |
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

A [native deal](rust/rules/src/state.rs) fixes the pool version and the two public deck formats. [Pool selection](rust/catalog/src/pool.rs) uses those saved values and the game mode when play resumes or rewinds. Keep the [ordered membership data](engine/cardPool2026.json) stable when adding cards or rotating formats. The [Rust catalog build](rust/catalog/build.rs) and [TypeScript reference engine](engine/cardPool.ts) share it. See the [native pool tests](rust/catalog/src/tests.rs) and [reference tests](tests/engine/cardPool.test.ts).

The [rewind tests](rust/server/src/native/matches/timeline/tests/checkpoints.rs) verify that the saved pool survives a restart and a rewind across builds. The TypeScript reference reader uses the position’s pool, then the match’s saved pin. A game that predates both uses the original 613 designs and its recorded public format. Reading a replay leaves the original recording unchanged.

### Development checks

Start with the [checks for the affected area](CHECKS.md#choose-checks). Use [Rust tests](rust/README.md#development-and-parity) for the backend, rules and database. For a release, Node runs `npm run check` and `npm run build`. The build runs [in-process TypeScript tests](rulingChecks.mjs), including the reference engine and AI, to link published rulings to passing assertions. These cases also check seat views and translated messages. CI verifies Rust behavior separately with the native suites. Private game state and card programs stay on the server.

`npm test` runs two suites in order. `npm run test:reference` uses Node to run the [TypeScript tests](tests), including the reference rules, saved positions, UI and media. Build the browser files before running the full suite. [`npm run test:server`](tests/server/native.sh) runs the Rust server unit tests and then the PostgreSQL cases selected by [CI](deploy/Dockerfile). Probes that need external deals, recordings or a comparison driver run separately. Unset `DATABASE_URL` and `TEST_DATABASE_URL` to use the checkout’s private cluster. For a focused change, run just the [affected checks](CHECKS.md#choose-checks).

`npm run check` starts with a [packaging check](deploy/check-packaging.mjs). Run it alone with `node --experimental-strip-types deploy/check-packaging.mjs`. It reads the [Dockerfile](deploy/Dockerfile) and its [context allowlist](deploy/Dockerfile.dockerignore) and shows the shortest import chain to a file missing when a build or test runs. It also checks the production server, database initializer and the Docker rules for every source file in the public media catalog. Keep native rules and recovery tests with their [Rust implementations](rust/README.md#where-to-change-native-behavior). The [ruling checks](rulingChecks.mjs) exclude media and server fixtures. Keep browser-facing rules tests independent of the running game.

The check follows relative imports, re-exports and literal dynamic imports. It also follows loaders and workers to their own imports when the script is a literal relative path, as in `register('./audit/tsx.mjs', import.meta.url)` or `new URL('./archiveWorker.ts', import.meta.url)`. It skips type-only declarations and the two local media-rendering paths. Update the [source selection reader](deploy/stage-files.mjs) if you change the Dockerfile’s copy conventions. Linux image tests still cover installed packages, generated assets, computed paths and files read at runtime.

Run `npm run test:profile` for the local TypeScript suite with the slowest files and individual cases. File times include worker startup and teardown. They overlap, so their sum can exceed the elapsed time. The workers reuse Node’s compile cache in the system temporary directory. Set `NODE_DISABLE_COMPILE_CACHE=1` to compare uncached runs. To profile one file in isolation, run

```sh
node --experimental-strip-types --test --import ./tests/auditGameplay.ts --test-reporter=./tests/audit/profile.mjs tests/server/continuations.test.ts
```

Browser and socket tests use the [Rust test server](tests/server/testServer.ts). Build it from `game/` with `cargo build --locked --release --manifest-path rust/Cargo.toml -p trace7-server --bin trace7-server`. The harness looks for `release/trace7-server` under `CARGO_TARGET_DIR`, defaulting to `game/rust/target`. Set `TRACE7_SERVER` to the full path of another matching binary to override that selection. See the [replay walkthrough](CHECKS.md#responsive-ui-checks) for an example with a disposable schema.

The game and the Playwright walkthroughs use the [same browser bundler](ui/bundle.ts). Always pair JavaScript with the stylesheet from the same build because CSS Module names can differ between entry points.

For all UI changes, follow the [responsive UI checks](CHECKS.md#responsive-ui-checks) across phone, landscape, iPhone Duo, flat foldable, tablet and desktop layouts. [Frame styles](ui/frame.css) enable the square layout for continuous viewports at least 560 CSS pixels in each dimension, up to 1080 pixels wide, with a width-to-height ratio from 4:5 through 5:4. Matches also use that row on taller inner screens down to 7:10 and under 940 pixels tall. [Handheld match styles](ui/table/handheld.css) position the controls and status on landscape and split displays. A reported fold, even one with no gap, determines the pane boundaries. The Playwright walkthroughs mute speaker output while keeping playback timing intact. For one-off browser checks, load the [same script](tests/audit/muteAudio.js) before navigation as shown in the [audit instructions](CARD_AUDIT.md#reproduce-the-checks).

### Card artwork

Card art uses the [shared catalog](cardStyles.ts). Register a stable style ID, a slot shared by its mutually exclusive looks, and the catalog card IDs and optional face numbers to replace. Use a single slot for a transforming family. Each print supplies still art and can include a separate animated image in `motion`. [Overdrive](server/overdriveMotion/index.ts) animates independent layers inside the illustration. Keep costs, text and the frame fixed. Include both images in the media export. The [Heist set](heist/overdrive.ts) supplies its own earn condition. The [match writer](rust/server/src/native/matches/rewards.rs) records earned IDs for each player. Profiles keep equipped IDs and prior unlocks. [Artwork resolution](ui/cards/artwork.ts) uses only visible faces and leaves card definitions, deck lists and replay data intact. These are local presentation preferences. Before displaying other players’ styles in multiplayer, verify ownership on the server and resolve each seat separately.

### Browser builds and downloads

Edit `game/index.html` to change the page shell. The build writes `public/index.html` with a SHA-256 URL and a matching subresource integrity attribute for each JavaScript and CSS bundle. The browser checks the bytes before executing the script or applying the stylesheet. Printed cards, voice clips, illustrations, fonts and icons use the same naming scheme. Replacing a clip or redrawing a scene gives it a new URL. These immutable files can be cached for a year. The HTML revalidates and account responses use `no-store`.

Every open tab can receive updates for the player's other matches. The browser keeps the board at the current seat and at most one other incoming board, since a new deal can arrive just before navigation. Reopening a match requests its current state. Match history and saved games are unaffected.

The [tab icon](public/favicon.svg) matches the header mark. When updating it, export the ICO at 16, 32 and 48 pixels and the Apple touch icon at 180 pixels with a solid background. All three files ship with the game.

On both public game domains, the browser loads these files from `/static/<sha256>.<ext>` on the same host. Cloudflare serves them from R2 through its CDN. Local play serves the same URLs from disk. PostgreSQL stores no browser bundles.

Generated data uses `/packs/<name>/<sha256>.json` and optional scripts use `/modules/<name>/<sha256>.js`. The HTML pins both sets of digests so changes to a translation can reuse the game scripts. Local games serve these files from `public/packs`. On both public domains the edge maps those URLs to the same immutable objects as `/static/`. This lets an open tab fetch a module or translation for the first time after its server retires. The browser verifies the bytes and can cache them for a year. See the [cold and warm reload measurements](COLD_LOAD.md).

The [browser build](ui/bundle.ts) emits a stable catalog of card data, formats and public rule metadata. Each game page fetches the catalog and UI scripts together, then runs the catalog first. The [linker](ui/linkModules.ts) keeps the React contexts, catalog bindings and CSS Module names in the same UI build. Hints, secondary screens and replay import load on demand. Each [optional script](ui/loadModule.ts) imports the matching UI script and can retry a failed request with the same integrity check.

When a new browser build is available, a [visible tab](ui/prefetchUpdate.ts) can fetch changed opening files at low priority. It skips reported cellular, slow and data-saving connections. The current game stays mounted until the player refreshes. **What’s new** gets its translation hashes separately from the server greeting and fetches only the selected language when opened. Changes only to release notes do not prompt players to refresh. Keep any keys also used by gameplay in the shared set in [localeData.ts](ui/localeData.ts). The language check catches overlaps.

The [lockfile](package-lock.json) pins npm versions and integrity checksums. Keep the [dependency notices](NOTICES.md) in sync with it. The build reads card art, card text and rulings from the sibling [library](../library/README.md) and [reference index](../reference/README.md). Gameplay needs no external services or model credentials.

### Saving a move

[Replay storage](REPLAY.md) explains how playback and recovery work. Replays show recorded outcomes alongside current card text and art. After an erratum, the wording can differ from the effect you see.

[Live recovery](REPLAY.md#resuming-a-live-match), playback and rewind use the same signed history. `native_matches` holds the seats, current head, branch and result. `native_steps` starts with a full opening and normally stores changes from the actual parent. The [frame reader](rust/live/src/manual/save/step.rs) authenticates the chain and restores a position without replaying old inputs. The installed rules rebuild the outstanding offer. Each viewer sees only facts they could see at that step.

A player move goes through the [Rust dispatcher](rust/server/src/native/commands.rs).

1. [Admission](rust/server/src/native/admission.rs) queues writers locally by owner, then by table once the relationship is known. Inside the transaction the server takes a shared account lock, checks the session and looks up the owner’s request ID. A matching receipt lets the server acknowledge a retry without repeating the move.
2. The [match store](rust/server/src/native/matches/store.rs) locks the game and verifies seat ownership. The server checks the revision and branch and resolves the [signed choice](rust/server/src/native/matches/board/keys.rs) against the current offer for that seat. A stale choice prompts a board refresh.
3. The server saves the [new frame](rust/server/src/native/matches/timeline/storage.rs), updated match and [retry receipt](rust/server/src/native/receipts.rs) in the same transaction. It rechecks the session before commit. With multiple replicas, the transaction also publishes a routing hint.
4. After commit, [delivery](rust/server/src/native/registry.rs) updates authorized viewers. The acting socket sends its queued board before acknowledging success. Other replicas use the hint to fetch the current state and check their own viewers’ access.

During a [rolling update](SERVING.md#changing-replicas-during-play), a tab keeps its board and chat mounted. It holds new requests in memory while the old server returns outstanding replies. The replacement checks access and refreshes active subscriptions before the tab sends waiting moves and messages.

A disconnect after dispatch can lose the reply even when the move commits. On reconnect, the [retry ledger](SECURITY.md#retry-ledger) checks the original request and rejects a reused ID with different contents. Without a receipt, a retry of a move, **Next move**, rewind request or answer must pass the recovery checks and leave the game past the submitted revision. A separate start guard outlives the receipt for solo starts, solo rematches and new rooms.

The [opponent timer and Next move](rust/server/src/native/matches/opponent.rs) share a planner. It reads the offer, releases the database connection and plans from the bot’s perspective. Under the writer locks it checks the saved document again before committing the move and bot memory together. [Step by step](rust/server/src/native/matches/pace.rs) pauses only after a visible play at the current revision.

New AI games use the [shared pace preference](ui/pacePreference.ts). Lessons have a separate browser setting. An explicit Auto or Step by step choice in any other AI mode carries over to new non-lesson games through the profile or guest storage. Older saves keep their pace. Only the human seat receives the signal for the opening decision. The [blocking tip](ui/table/useGameTip.ts) uses the existing one-time claim and skips players who already chose a pace. A lesson cannot consume the claim.

Eligible finished games can reopen for up to 30 minutes. The deadline closes rewind even if the [retention worker](REPLAY.md#retention) runs later. Recorded views have their own expiry. Historical recordings in `native_archives` support authorized playback only. Resuming a game always requires a playable native save.

Before switching builds, [back up the database and signing keys](#postgresql-and-backups). Check the candidate against a private restore using the [Rust save checker](rust/README.md#checking-native-saves) and, for managed databases, [archive verification](deploy/README.md#native-database-recovery). The [TypeScript preflight](REPLAY.md#checking-an-update) applies to historical reference databases.

## Rules and content

Run `npm run check:cards` to verify the [constructed card audit](CARD_AUDIT.md). The [outcome table](bench/constructed-outcomes.tsv) lists the named test for each measured rule across all 2,014 designs, including those without published rulings. The [earlier per-card results](bench/card-audit.csv) list the desktop and touch controls exercised in the original six-cycle review.

[Rust rules](rust/rules/src) implement costs, queries, effects, modifiers and triggers for the server and simulations. The [card catalog](rust/cards/src) supplies behavior and funding metadata. The [TypeScript registry](registry.ts) maps canonical IDs to the [reference implementations](engine/api.ts) used by the ruling audit.

Each [decision](rust/DECISIONS.md) pairs the rule that offers a choice with the rule that applies its answer. A playable position identifies the open choice and progress of each active ability. For example, during a psi game the server can restore the sealed bid, rebuild the Runner’s legal bids and continue with payment. Menus and prompts are generated when the decision opens. See the [card behavior review](rust/CARD-REVIEW.md), [reference examples](engine/cards/README.md#active-card-abilities) and [recovery guide](REPLAY.md#what-ships-today).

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

Run `npm run check` for [language coverage](tests/checkLanguages.ts) and [gameplay source checks](tests/checkGameplay.ts). These check literal keys, finite sets of interface keys inferred by TypeScript, argument names, placeholders, interface text, release notes and errors across all language packs. During `npm run build`, [the runtime audit](tests/auditGameplay.ts) checks the actual seat projections exercised by engine, heist, match and ruling tests. It rejects missing messages, invalid captions, legacy output and unresolved keys. The [release build](deploy/README.md#rust-release-checks) checks the same gameplay keys against all translations together. Cover new dynamic combinations in the relevant rules tests. Run `npm test` to include the historical database comparisons.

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

Current databases use [schema 30](deploy/README.md#native-database-recovery). Preserve `native_matches`, `native_steps`, `native_rooms`, `native_archives`, accounts, permissions and signing keys in the same backup. A [portable replay](REPLAY.md#portable-file-format) contains only the exported perspective and cannot restore a playable game.

Work on a private copy of an older backup. For pre-v3 recordings start with [release 183](REPLAY.md#upgrading-stored-recordings). For v3 recordings that predate the message migration use [release 197](REPLAY.md#migrating-v3-messages). Populated original tables still require [conversion and verification on schema 28](rust/README.md#upgrading-an-existing-database) and a recovery rehearsal before retirement. Starting the current server cannot convert those saves.

For a private backup of the launcher-managed cluster, use the following commands inside `game`. Keep a protected copy of the dump on a separate disk, outside `public`. It includes private hands, chat, hashed credentials and the state of recovery keys at backup time.

```sh
umask 077
./postgres run pg_dump -Fc --exclude-table-data=public.sessions \
  --exclude-table-data=public.join_push_devices \
  --exclude-table-data=public.join_push_deliveries \
  --exclude-table-data=public.email_verifications -f "netrunner-$(date +%Y%m%d-%H%M%S).dump"
```

Push devices reference sessions and queued deliveries reference devices. Omit all three sets of rows together. Keep the table definitions, push keys and choice signing key with the games. For an older archive that omitted sessions alone, use `pg_restore -l` and exclude only the two dependent push tables’ `TABLE DATA` entries from the list passed to `pg_restore -L`. Check the restore on an isolated database.

Restore to an empty, isolated database with `pg_restore --single-transaction --no-owner --dbname="$DATABASE_URL" backup.dump` before launching. For a current local restore, point `DATABASE_URL` at that copy and run `npm run check:saves` from `game/`. For managed recovery, follow the [deployment procedure](deploy/README.md#native-database-recovery) and run `trace7-server --check-saves` and `trace7-server --check-archives` as the restricted runtime role before serving traffic. Players sign in again and request fresh verification links. Rotate `GOOGLE_COOKIE_SECRET` before serving a restored database to invalidate outstanding Google proofs. A restored password or recovery key may predate a change. Accounts and guest ownership also revert to the backup date.

## Hosting

The game only binds to loopback. `PORT` changes the HTTP port. For access from another computer, follow the [hosting and security guide](SECURITY.md). Configure a local HTTPS proxy and `PUBLIC_ORIGIN`. Public sign-up is closed by default. Direct HTTP on the LAN is disabled.

Passwords use salted [scrypt](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html#scrypt). Recovery keys and random session tokens are stored as hashes. Session cookies are HttpOnly, SameSite Strict and Secure on HTTPS. Sign-in and recovery attempt limits are shared across game processes in PostgreSQL. The host can access the database. Operators manage backups, monitoring, moderation and account recovery.

## Admin dashboard

With the [optional opponent library](deploy/opponents.md) installed, administrators
can select **Neural** above Hard in Skirmish. It knows both starting lists.
These games stay private, including their replays and profile results.

Existing and new accounts start as players. After an operator [grants admin access](SECURITY.md#admin-access), refresh the game and choose **Admin** on Home or open `/admin`.

- **Reports** shows open and closed reports. Search by receipt, text, player, screen or match. Filter for reports with or without a match and sort by submission date. **Reported move** opens the linked board with both sides visible. The bug icon above the timeline jumps back to that move. **Watch live** follows the current game. Closing a report keeps it in **Closed**.
- **Replays** includes saved solo, guest and multiplayer games, even when replay sharing is off. Inspect both hands, facedown cards, deck order and the match log. Filter by game type and status, then sort by start time or latest activity. Use **Flip board** to change ends.
- **Live games** puts the most recently active games first, including private games with spectating off. Filter by game type or activity in the last 15 minutes. The clock shows time since the deal, a move, an applied rewind or a seated chat message during play. Older games without an activity time use their start time. The online count shows signed-in players connected to Trace Seven, even if they’re on another screen. Guest games have no presence indicator. **Watch live** is read-only and silent. It leaves the spectator count, roster and chat alone.
- **Users** lists accounts by join date or name. Filter by role. Open **History** or select a player name in a report or game to see that account’s games. Finished results can remain after replay expiry.

PostgreSQL searches and sorts [stored summaries](rust/server/src/native/admin/games.sql) for both live games and historical recordings. A native game takes precedence over any recording with the same ID, even when the game expires. Only the selected page of up to 20 games needs the full match details. Use the arrows or select the page number to jump. **Reset filters** restores the defaults. Searches and selections stay in the URL fragment. **All users** returns to the same filtered page after you inspect a player’s history. Hover, focus or tap the info button beside a game list’s heading for viewing details.

At the top of the first **Live games** page, the list refreshes every minute while visible. It pauses when you scroll down, focus a result or hover over a result button. The refresh button shows the last update time. Elsewhere, new entries wait until you refresh or change filters. New activity can move existing games between pages. Closed reports, ended games and expired recordings can still leave the list. If the last page empties, you land on the last remaining page.

## Public Kubernetes deployment

### Media storage

[Cloud Connector](https://developers.cloudflare.com/rules/cloud-connector/) routes `/static/` on both game domains to the `trace7-public-assets` R2 bucket. Each zone has its own R2 custom hostname. A request for `/static/<sha256>.<ext>` reads that same key in the bucket through the CDN, without a Worker invocation. The HTML shell, web manifest, accounts and gameplay WebSockets go through Cloudflare Tunnel to DigitalOcean. Local play uses files in the checkout.

To add artwork, register its logical path in [scene sources](ui/art/sources.ts) or the [public inventory](deploy/media-paths.mjs). Use the resolved URL for every layer, including SVG images and previews. Keep card identity, form and layout independent of that URL. A staged browser build fails if the inventory and export differ. The media stage needs only the source files listed in the [Dockerfile](deploy/Dockerfile).

The [serving diagram and route counts](SERVING.md) show how the browser, CDN, game and database fit together. The [media export](deploy/stage-media.mjs) lists only files the game serves, including the static Heist faces and font licenses. CI keeps the full media manifest in the handoff. The production image carries its SHA-256 and a read-only redirect index. The publisher verifies the handoff, adds the image’s scripts, styles and data packs, and records the combined manifest in the private `trace7-browser-bundles` bucket. The public bucket contains only the fingerprinted file bodies. Drafts, release records and credentials stay private.

CI uploads missing files and checks both the flat objects and the [actual browser URLs](deploy/README.md#browser-files-during-a-rollout) through both public domains before changing Kubernetes release intent. Files used by the live release or a pending deployment stay in the public bucket regardless of age. Scripts, styles and data packs stay public for 30 days after their last reference. Before removing an unused public object, CI verifies a private copy under `retired/media/native-static/files/`. R2 expires that copy after 30 days. A fresh browser-cache entry can outlive the public object. For a manual audit, take `media-manifest.json` from that run’s CI handoff. Compare its SHA-256 with `media-manifest.sha256` from the digest-pinned release image. From the repository root, run `python3 -B game/deploy/check_public_media.py path/to/media-manifest.json` to sample public media and verify the live HTML and opening files.

The [recovery workflow](../.github/workflows/media-recovery.yml) reconciles assets after failed, cancelled or timed-out releases. It uses the same deployment lock and checks live intent before archiving unused files. A retained container image alone does not guarantee its media is available. To restore an earlier game, publish and verify its assets through the release pipeline before directing players to it.

The normal and recovery media jobs request a 50-minute archive budget inside a 55-minute job. This leaves five minutes for startup and shutdown during large asset replacements. Only the media steps opt in. Older workflow attempts retain the runner’s 32-minute default. If a job stops partway through, the next reconciliation checks the remaining public files against the protected releases and verifies each archived copy before removing its public copy.

### Search and public guides

The [browser build](build.mjs) renders the [connecting screen](ui/entryPages.ts) and three [public guides](ui/publicGuides/page.ts) into HTML. Home and game bookmarks keep the title **Trace Seven**. Each guide uses its heading and the game name for the page title, and its introduction for the description. Its text and links work without JavaScript. The [translation script](ui/guideLanguage.ts) localizes the page and its metadata using the same language preference as the game. The guides have their own stylesheet and need no game bundle or lobby connection. The [guide copy](ui/publicGuides/copy.ts) stays out of the game’s language packs.

The homepage opens directly into the game. The introduction and guide links stay available while connecting and downloading the first language. The connected menu replaces them when ready. Game bookmarks skip the introduction.

The server advertises only the homepage and guides in `/sitemap.xml`, referenced from `/robots.txt`. It uses `PUBLIC_ORIGIN` for canonical links and sitemap URLs, or the validated local origin in development. After publishing, check [the public sitemap](https://traceseven.net/sitemap.xml) and inspect the homepage and a guide in [Google Search Console](https://search.google.com/search-console). The rendered page should contain the heading and links even without the lobby connection.

### Release workflow

The GitHub repository is [PenguinToast/trace-seven](https://github.com/PenguinToast/trace-seven). The runner configuration and release checks in the home infrastructure project must use the same repository name. The runner labels and GHCR package still use `netrunner`.

The production game is served directly at [traceseven.net](https://traceseven.net/) and [netrunner.penguintoast.net](https://netrunner.penguintoast.net/). Both connect to the same game and PostgreSQL database in DigitalOcean. The branded aliases `trace7.net`, `www.trace7.net` and `www.traceseven.net` redirect to the primary address, `traceseven.net`, preserving the path and query string. The home infrastructure Terraform project defines the cluster, network, storage, release controller and workloads. The public connector reaches the game through its in-cluster proxy.

The [production workflow](../.github/workflows/production.yml) runs on pushes to `main` that touch its listed inputs. Markdown under `game/` and the monitoring directory are excluded. A manual run on `main` can also rebuild. Deployment requires `TRACE7_DEPLOY_ENABLED=true` and a run without `mirror_only`. The `netrunner-build-k3s` runner on the home mini PC builds and tests the image and publishes it to GHCR. The protected `netrunner-k3s` job [copies the complete image](deploy/mirror_release.py) to the private [GitLab registry](https://gitlab.com/PenguinToast/trace-seven-registry/-/container_registry). It hashes the manifest returned by both tag and digest before requesting a Kubernetes rollout.

The branch-protected `trace7-production` GitHub Environment uses `TRACE7_GITLAB_IMAGE_REPOSITORY=registry.gitlab.com/penguintoast/trace-seven-registry`. Its `TRACE7_GITLAB_PUSH_JSON` secret contains a Docker configuration for a project deploy token with `read_registry` and `write_registry`. DOKS pulls with a separate `read_registry` token. Both [project credentials](https://docs.gitlab.com/user/project/deploy_tokens/) stay valid until revoked. The infrastructure project manages them through SSM. Renew the expiring GitLab account API token from the Terraform workstation. Keep it out of GitHub and Kubernetes. The deploy job reads GHCR with its job token.

The deploy job receives `TRACE7_API_SERVER` and `TRACE7_CA_PEM` as variables. The protected `TRACE7_ISSUER_TOKEN` secret holds the dedicated Kubernetes issuer credential. Its only write permission is requesting a short-lived token for the release service account. An operator can revoke it by removing its Kubernetes token Secret or RoleBinding.

The protected environment has separate credentials for the public asset bucket (`TRACE7_STATIC_ACCESS_KEY_ID`, `TRACE7_STATIC_SECRET_ACCESS_KEY`) and the private release records and archive (`TRACE7_BUNDLES_ACCESS_KEY_ID`, `TRACE7_BUNDLES_SECRET_ACCESS_KEY`). The game pods receive neither. CI reads both pages, scripts, packs and stylesheet from the digest-pinned image and checks their hashes and subresource integrity before publication.

The build job keeps the deploy runner’s Linux/amd64 Skopeo image in the game’s GHCR package under `ci-skopeo-<manifest hash>`. On first use of an approved digest it copies that exact manifest from Quay and verifies it in GHCR. Subsequent builds verify the retained tag, and deploys pull from GHCR by digest. Keep the tag when cleaning the package. To update Skopeo, set `SKOPEO_DIGEST` in `deploy/mirror_release.py` to the official Linux/amd64 manifest for the new version and update its version comment.

Each release has a `main-<run>-<commit>` tag in both registries. Kubernetes uses the tested digest for the game and schema initializer. A manual `mirror_only` run can stage a tested image without selecting it for production. During recovery, the infrastructure operator uses the most recent production Ready receipt and verifies its exact digest in GitLab before creating the containers. Public traffic can resume after the chosen release and its static assets pass verification. GHCR retains the original releases.

The deploy job records the candidate run, commit and image digest as pending in the private `trace7-browser-bundles` bucket at `recovery/latest-ready.json` before updating cluster intent. The separate `record-ready` job rechecks the selected run and both image digests on the available game replica, finalizes the receipt and reads it back. Older retries cannot overwrite a newer release. A pending receipt pauses automatic recovery when the previous cluster is unavailable. If only the finalizer failed, rerunning the failed jobs can complete the receipt without rebuilding or redeploying.

The [mirror](deploy/mirror_release.py) preserves the OCI index, runtime and build attestations. The copy and manifest checks share a five-minute budget. Transient network and service failures can retry after 2, 4 and 8 seconds. Authentication, quota and digest errors stop promotion. Rerun the failed job after resolving the cause. The deployment runner logs phase timings and error categories without printing credentials or registry response bodies.

The [release client](deploy/push_release.py) exchanges the issuer credential for a ten-minute namespace token. For a longer rollout it can renew that token to keep observing the Deployment for up to 30 minutes. A renewal rechecks the selected intent and never repeats the promotion. The separate readiness confirmation retains its eight-minute limit. The release client updates the single `trace7-release-intent` ConfigMap with the digest and workflow run number using the current resource version. A retried run can confirm the same digest, and a newer run takes precedence. The release controller applies that digest to the game and its schema init container. CI reports readiness once the controller has applied the requested run and Kubernetes reports one updated, Ready and available replica.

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

Use [failure diagnostics in Tempo](monitoring/README.md#reproducing-a-failure) to match a failed command to the serving release, bug report, saved position and stack frames. Search by verified game ID and reporter key. Treat trace links as private. Metrics and successful deliveries omit these identifiers.

The game records HTTP duration by route group and status class. The separate `trace7_http_requests_total` counter also includes the method. WebSocket measurements cover open connections, queue wait and command duration by operation or by category and outcome. Use the queue histogram to distinguish a slow command from time spent waiting behind earlier work. To investigate spikes, compare the [per-operation counts, latency and archive work](monitoring/README.md#websocket-commands-by-operation) for the same release and five-minute window. The socket gauge counts connections, so a player with two tabs can appear twice. Metrics use fixed categories and omit player identifiers, request URLs, OAuth parameters and command contents.

Match activity counts after the database commits. Balance panels count only the first result and separate concessions from played outcomes. AI and restore attempts include work that never commits. Timings for AI decisions exclude scripted choices and animation delays. See the [monitoring guide](monitoring/README.md) for panel definitions, sampling limits and rollout checks.

Home Prometheus initiates the scrape through the firewalled DOKS API using a dedicated read-only identity for the collector's metrics Service. New `trace7_` game metrics can reuse existing labels without infrastructure changes. Register new label names once in the collector’s `transform/labels` list in the [home infrastructure project](https://github.com/PenguinToast/penguintoast-infrastructure/blob/main/infrastructure/trace7/monitoring.md#where-samples-come-from). A successful scrape can still omit filtered series.

### Registry retention

Terraform configures [GitLab cleanup](https://docs.gitlab.com/user/packages/container_registry/reduce_container_registry_storage/#how-the-cleanup-policy-works) to run daily. Only `main-<run>-<40-hex-commit>` tags are eligible. Keep the newest five and any under one day old. Four tags outside that policy protect releases independently of their age. GitLab reclaims unreferenced content separately. The GHCR originals remain available for recovery.

Before updating the pending receipt or Kubernetes intent, the [publisher](deploy/release_pins.py) checks the current workload, intent and recovery record against all four pins. It stages a new digest under `pin-pending` or `pin-pending-next` without displacing the only reference to a required release. A manual mirror never moves a pin. If both slots are in use, reconcile the previous rollout before retrying.

After `record-ready`, the branch-protected `trace7-registry-retention` job verifies the running release and finds the last distinct successful deployment from GitHub Actions. Its environment holds `TRACE7_API_SERVER`, `TRACE7_CA_PEM` and the read-only `TRACE7_RETENTION_OBSERVER_TOKEN`. It has read access to Actions and source and needs no registry credentials. A superseded run leaves the pins and assets alone.

The protected `pin-release` job runs alongside media retention. It checks the authority against the current intent, both Ready container images and the finalized recovery record. It updates `pin-rollback` and `pin-live` by digest, verifies each write and points both temporary slots at the live image. If a response is lost, retry the failed job. A retry rechecks the cluster before changing pins. Keep production writes serialized under `netrunner-production`.

### Building and running the production image

Each production job that needs repository files allows one minute for
its sparse checkout. If the connection stalls or the checkout fails, it
retries once with the same paths and a three-minute limit. Each job checks
the commit against the workflow SHA before running repository code. The
release job uses a fresh Docker daemon. CI fetches the
commit history and explicitly requests each historical version of the
release notes by its Git object ID. This keeps the append-only check
independent of which files the checkout already has.

The Docker build includes only the benchmark helpers and fixtures imported by the AI tests and log audit. Run `npm run check` in a full checkout to also type-check the standalone benchmarks in [tsconfig.json](tsconfig.json). The production image excludes the benchmark directory.

[The CI checkout](deploy/checkout_media.py) checks the revision and [asset lock](assets.lock.json) against Git. The protected build job fetches private originals by SHA-256 with a read-only credential scoped to that step. It verifies every path and records the lock digest before building. The handoff inventory includes both Git-tracked public files and direct sources pinned in the lock. See [source storage](ASSETS.md) for development and recovery.

The build runner reuses raw originals from the 6 GiB SSD mount at `TRACE7_MEDIA_CACHE`. Its `sources-v1/` directory holds SHA-256 objects for the current lock. Jobs on this repository’s build pool can read these files, including non-main jobs. Only the protected main jobs get the R2 reader. Cache misses and corrupt objects fall back to the bucket. Each checkout logs hit and download counts and bytes. Keep production credentials on the deployment runner and all source credentials outside Docker.

The named Buildx builder, `trace7-ssd`, reuses BuildKit state on the mini PC’s SSD across jobs. The home infrastructure project configures cache garbage collection and pins the BuildKit image. CI pushes the tested runtime image to GHCR and skips exporting a second copy of its layers to the Actions cache. Losing the SSD cache requires a cold build and verification of every face. CI never writes a complete tree of expanded SVGs. The lockfile keys the dependency layer.

The [Dockerfile](deploy/Dockerfile) shares fixtures between the log audit and the browser build. Each stage adds its own test inputs. The packaging check follows imports at each step. The `browser-tests` target combines source checks with the generated browser and media manifest. The Rust image keeps the stamped manifest in a separate layer so a new commit can reuse unchanged browser files on the game worker.

The integration build and image publication each have a 15-minute limit. The Rust tests and disposable database checks share a separate 30-minute step. To diagnose a stall, open **Monitor the integration build** or **Monitor image publication** in Actions. Each monitor checks the builder’s loopback-only profiler and records resource usage at startup. At 12 and 14 minutes it logs grouped Go stacks, CPU, memory, disk and network I/O, process count and free space where available. Compare the two samples with the last build log line. The workflow stops each monitor when the corresponding step finishes. A probe failure cannot fail the release. If publication times out, check the registry before retrying because the image push may already have finished.

CI derives an ordered list of paths from the browser sources. If the list, mounted media, exporter and base image are unchanged, BuildKit reuses the manifest and index. When a file changes, the exporter hashes the pinned files, compressed printing records and referenced images. Only new or changed printings need their SVGs reconstructed and checked against the SHA-256 pinned in each record. The browser build checks the manifest against its catalog and verifies the thumbnail and full-size pairs.

The SSD keeps each verified SVG's length and ETag by printing digest and path in a disposable BuildKit cache mount. The exporter authenticates the cache with HMAC-SHA-256 using a random key from the intermediate decoder layer. A cache miss, damaged cache or new decoder forces fresh verification. A stale source digest fails the build. Only the current catalog's records are kept, and no cache or key goes into the release. Run `node --test deploy/test-stage-media.mjs` in `game/` to exercise reuse, invalidation and corruption checks offline.

The [offline file tests](tests/media/files.test.ts) run on Node with external networking disabled and mounted sources read-only. They stage each requested object in RAM, check its size and SHA-256 against the manifest and exercise the file handler over loopback. The [external client](deploy/check-native.mjs) separately checks the Rust image’s live HTTP responses.

For deployments, the protected runner lists public R2 fingerprints and passes only keys to the build runner. [Buildx Bake](deploy/ci.hcl) loads the Node client and Rust release images and exports the [handoff](deploy/media_handoff.py) directly to the runner. The handoff includes the manifest and source/ETag index. If generated files are missing, one decoder streams them in scan order. The packer checks their lengths, SHA-256 digests and ETags while writing the XZ tar archive. A warm handoff starts no decoder. Inventory changes affect only the handoff. CI uploads it after the tests pass. Mirror-only and build-only runs skip the inventory and handoff. Only local and packed servers load the full JSON manifest. The production server resolves named URLs on demand from `media-redirects.sqlite`.

[Publisher limits](deploy/media_limits.py) cover 200,000 routes including aliases and browser files, 32 MiB per metadata file and three non-overlapping public catalogs. Listing and inventory bounds scale with the route limit. CI warns at 80% of manifest, route or projected public capacity. Review these limits with the separate retention worker before adding a large set or language.

The [publisher](deploy/publish_media.py) checks the SHA-256 of the raw handoff manifest against `media-manifest.sha256` in the digest-pinned image, adds the browser bundles and checks the combined manifest with the runner’s mounted retention parser before mirroring or writing release records. Update the infrastructure project’s native retention and recovery tools first if the parser rejects the release. The protected runner checks R2 again. An unchanged object can reuse its earlier verification when its key, size and ETag match. Even if the workload and intent both point to a retry, the planner can still use the [last Ready manifest](deploy/README.md#public-asset-verification). If a skipped generated object disappears, rerun **all jobs** to refresh the inventory. Missing originals come from the release lock and private source bucket. Small Git files such as icons and fonts come from the sparse checkout. Both archive passes stream from disk, first verifying the complete delta before registration and then feeding at most 12 concurrent uploads. R2 checks the SHA-256 sent with each upload. The publisher verifies the stored checksum and checks a fresh inventory before cutover.

[CI](../.github/workflows/production.yml) runs the Rust rules, server, recovery and database tests in `native-tests`, including frozen recordings and a private PostgreSQL cluster. The packaged initializer installs [schema 30](deploy/README.md#native-database-recovery). The workflow checks the ledger, restricted grants, and a live rerun with two replicas. The [hosted drill](rust/checkHosted.mjs) also plays a signed move on an isolated restore.

The [native board check](tests/checkNativeViews.ts) passes compact Rust projections through the browser decoder and React decision controls before publication. See [how to run it locally](CHECKS.md#native-board-check).

The `native-client` image checks two replicas of the Rust `runtime` image over HTTP and WebSocket. Guest games resume across replicas in both directions. CI repeats initialization with both replicas serving, verifies archived recordings and checks the playable saves. Successful releases publish `ghcr.io/penguintoast/netrunner:sha-<full-commit>`.

Build the production image from the **repository root** with `docker buildx build --load -f game/deploy/Dockerfile --target runtime -t netrunner:local .`. The image starts `/usr/local/bin/trace7-server` in `/srv/netrunner/game` as UID 1000. It listens on loopback port 4310 and expects a same-pod reverse proxy for HTTPS and WebSocket traffic. Production sets `PUBLIC_ORIGIN=https://traceseven.net`, `PUBLIC_ORIGIN_ALIASES=https://netrunner.penguintoast.net` and `PUBLIC_REGISTRATION=1`.

The same digest also gets a GHCR `main-<workflow-run-number>-<commit>` tag. Retrying an older run keeps its original number.

The Deployment normally runs one game pod. During a rolling update Kubernetes starts one extra pod and waits for it to serve before retiring the incumbent. With `GAME_MULTI_ACTIVE=1`, each pod handles HTTP and WebSocket connections from its own loopback proxy and runs game logic itself. Game pods can run on different nodes with access to the same PostgreSQL Service. They need no game volume, direct network connection to each other or sticky sessions. PostgreSQL runs in a separate StatefulSet with its own persistent volume.

Transactions lock the affected match or room. Each write and its retry receipt commit together. Keep the most recent 512 receipts per seat for about an hour. On reconnect, the browser resends an interrupted game request with its original connection ID. A command held in the tab during a restart gets the new connection ID on its first send. A replacement pod returns the committed result or attempts [guarded recovery](SECURITY.md#retry-ledger) for an interrupted start or board action. PostgreSQL notifies the other pods after commit. Each sends updated views only to the appropriate seats. Each serving replica holds a shared maintenance lock, so imports and incompatible migrations require stopping all replicas first.

During a PostgreSQL restart or planned switchover, route the database Service to the single writable primary. [Startup and initialization](rust/database/src/native.rs) allow up to 90 seconds to find the writable primary. Additional connections use a five-second deadline. Temporary connection failures and read-only primaries trigger bounded retries. Authentication, permissions and migration failures stop startup. The server starts accepting traffic after acquiring its locks, subscriptions and serving release.

If a live session loses its locks or subscriptions, the game asks browsers to reconnect and exits. Kubernetes starts a fresh process. Run `./play` again for a standalone local game. Never retry a transaction automatically after losing the commit acknowledgement. Check the original receipt as above. During a planned switchover, stop writes on the old primary and confirm all committed WAL has reached the standby before promoting it. Changing the Service alone leaves established connections open.

The [schema init container](rust/database/src/bin/trace7-init.rs) takes the owner's `DATABASE_URL` and the existing runtime login name in `GAME_RUNTIME_ROLE`. Give the game container the restricted login's own `DATABASE_URL`. A current schema can be checked while the incumbent serves. Adoption of an existing standalone native store requires exclusive ownership.

Games created by Rust stay in [native storage](rust/database/sql/baseline.sql) after they finish. The [authenticated archives](rust/server/src/native/recordings.rs) preserve historical matches and rooms from the cutover, including retained branches absent from playable copies. Keep the [ledger](rust/database/sql/ledger.tsv), archive data and signing keys in every recovery copy. A fresh database gets the current schema in one transaction. Existing databases must pass [startup checks](rust/database/src/native/schema.rs). Recover older backups with the [pinned conversion tools](deploy/README.md#older-backups).

Accounts without a replay preference share automatically at the end of their next multiplayer game. [Admin access](SECURITY.md#admin-access) follows account identity. Each Timing change updates only its setting for that side in the same transaction as the match. Opening positions record both seats’ settings. New matches start on Smart until the player changes a setting. Room creation saves the host’s choices without changing existing rooms. Session renewal preserves the original sign-in time.

Use the image's default command for the game container. In the external Deployment, change the **schema init container** command and clear its old arguments together with the image change. The Rust image contains neither Bun nor Node.

```yaml
command: ["/usr/local/bin/trace7-init"]
args: []
```

Keep the working directory and role separation unchanged. Rehearse the upgrade and restore procedure before switching traffic. An earlier TypeScript image cannot resume Rust matches. A rollback requires a build that can read the current saves or a coordinated database restore that accounts for newer writes. See the [deployment prerequisites](deploy/README.md#deployment-prerequisites) and [WebSocket limits](SECURITY.md#server-runtime).
