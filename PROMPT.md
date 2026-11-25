# Build the offline card-game platform

You are the engineer and game director. Work in the supplied directory. Implement a playable web application in TypeScript, with PixiJS rendering the table and React handling navigation, deckbuilding and accessible controls. Deliver running software, a local server, saved progress and repeatable acceptance checks. A visitor should be able to start a campaign, host a lobby for a friend, finish a match, and revisit it from the replay library.

## What you have

Read `engine.md`, `multiplayer.md`, `presentation.md` and `campaign.md`. Inspect the local `fixtures/` manifest, rules, cards, art and worked examples together. Use `toolchain/README.md` to install the dependencies once before working offline and run the smoke build. Keep the handoff inputs intact and put your application in its own directory.

The playable inputs are small, original fixtures for proving the platform. The `reference/` directory is a factual Netrunner catalog and source inventory. It has no executable card behavior or complete playable content for that title. Keep the reference index out of the runtime card registry. Build the fixture match through the same production paths that a larger original game pack will use. For a supplied original game pack, use its rules, cards, visuals and rulings for campaign authoring. Record which pack the finished app supports and exactly how much of it is playable. The offline environment has no external documentation, APIs, CDNs, hosted databases or image services.

## Product requirements

1. **A polished table.** Give the board a legible visual hierarchy, distinctive original art direction and responsive motion. A player can inspect a card, undo a reversible decision, see why a decision is locked, hold the next response window, and recover a dropped connection without leaving the match. Use Hearthstone as a benchmark for interaction quality. Derive the layout, assets and audio from this project’s own visual design.
2. **Two real players.** Run an authoritative server serving the client and handling authenticated seat commands over WebSocket. Friends on two browsers or machines can find or privately join a room, select sides, submit legal decks, ready up and play to a recorded result. Restore an active match after either player refreshes or the host process restarts. Let both opt into a rematch.
3. **A card-authoring API.** Model legal moves, costs, ordered choices, timing, visibility and derived values in the rules package. Let reviewed TypeScript card modules run their own logic through typed queries and effects. An artist can change a face and a designer can implement a new interaction without editing the core reducer. Version their inputs separately. Implement at least four mechanically different cards this way, then demonstrate adding one more as a registry-only change.
4. **Fluid timing and safe undo.** Support preauthorized passes, explicit stops and persistent choices. Mark the first genuinely new disclosure to either player as an undo boundary. Validate undo and stale inputs on the server, including when a player changes windows, reconnects or submits twice. Explain an unavailable undo without telling the requester a secret.
5. **Three replay views.** Reproduce what each player knew at each historical step. An authorized postgame review can reveal the whole table. Include seeking, speed, pause, action log, active branch and perspective selection where permitted. A player-view export must itself be safe to share.
6. **Single player with stakes.** Teach through decisions and consequences. Use original characters and write the scenes. Offer a guided opening, practice, meaningful deck edits and a finale. Reuse the multiplayer engine, validator and projection for bots. First deliver one complete lesson ending in a deck edit and rematch using the fixture pack. Then ship the six-episode campaign in `campaign.md` with an original playable pack. Give the two sides different objectives, information and deckbuilding decisions. Add original cards as needed to make both reward paths viable.

## Implement in playable increments

| Increment | Evidence required before continuing |
| --- | --- |
| Local headless match | Load the fixture pack. Validate both decks and resolve a recorded game to its expected outcome. Serialize and resume a choice. Check both seat projections along the way. |
| Two connected seats | Finish a match in two independent sessions. Exercise competing seat claims, a retried command, disconnect and reconnect. Restart the server with a match in progress. |
| Playable table | Finish the same interaction with pointer, touch and keyboard. Timings and game state remain correct with animation disabled. See the event that changed the board and the decision available next. |
| Replay and undo | Compare recorded live views with replay at every decision. Seek to a point before a reveal. After undo, old commands fail and the replay follows the chosen branch. Inspect a seat export directly for hidden data. |
| Deck editor and campaign | Edit and validate a deck, save it, use it in a lobby and play through the available authored story. Relaunch during reward selection. Verify progress and reward counts. |

Use a local durable store, e.g. SQLite. Keep core rules free of renderer, database and socket imports. Give the client real reconnect and error states. A milestone completes when its behavior works through the normal UI or documented headless entry point.

## Content and evidence

Define a versioned pack manifest with game ID, rules version, stable card IDs, named deck formats, card-module registry, local art paths, rulings keyed to card IDs, scenarios and authored decks. Treat printings and alternate art as presentations of a definition. Keep historic versions addressable for saves and replays. Check referenced files, duplicates, legality and missing implementations during the build. For each ruling, bind a minimal initial state and a named assertion to the interaction it governs.

Include one local start command, an offline build command, how a second browser joins, and how to recover a saved match. Deliver a short coverage table with counts of card definitions, executable cards, implemented rulings and playable missions. Include commands and observed results for deterministic replay, privacy, safe undo, lobby recovery, deck legality and campaign progression. Identify gaps by name. Screenshots and a scripted click-through are supporting evidence for the real multiplayer and campaign paths.
