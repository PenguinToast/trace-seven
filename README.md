# Netrunner · Second Shift

An unofficial offline implementation of Null Signal Games’ Netrunner with an original rules engine, a campaign, AI opponents and local multiplayer.

Run `./play` here and open [the game](http://127.0.0.1:4310). You need Bun 1.4.4, Node 22.13+, npm 10+ and PostgreSQL. On first launch, npm downloads the locked dependencies from your configured registry. Artwork and voice clips are included, and the game runs offline after setup. Local saves and generated builds are ignored by Git.

Read the [game guide](game/README.md) for controls, development commands and save behavior. See [checks](game/CHECKS.md) for verified behavior and [AI results](game/AI.md) for match data.

After the teaching games, try [faction sparring](game/SPARRING.md). All seven decks meet the bundled [Startup and Standard ban lists](game/FORMATS.md).

For remote play, follow the [hosting and security guide](game/SECURITY.md). Keep the local launcher and database off the network.

## Original offline card-game handoff

The following notes describe the workshop that preceded the game. The optional ZIP files are excluded from Git.

## Development model

Extract `platform-prompt.zip` into the model's writable workspace and submit the contents of `PROMPT.md` as its first message. Give it filesystem access to the extracted files. Reading only the prompt in a chat box leaves the model without the fixtures and build instructions.

The prompt specifies the React/PixiJS table, TypeScript card extension API, multiplayer lobbies, hidden-information replays, safe undo and deckbuilding campaign. Its playable examples use eight original cards. The prompt targets the reusable platform and those original examples. The Netrunner collection in the parent workspace is a separate local reference library.

| File or directory | Use |
| --- | --- |
| `PROMPT.md` | Main model instruction, scope and implementation milestones |
| `engine.md` | Deterministic rules, card code, timing, priority, visibility and undo |
| `multiplayer.md` | Room lifecycle, durable commits, reconnect, postgame sharing and two-browser checks |
| `presentation.md` | Table layout, feedback, animation, accessibility and performance |
| `campaign.md` | Six-episode story, learning sequence, deck rewards, opponent policy and saving |
| `fixtures/manifest.json` | Original test cards, executable examples, sample decks, art, rules and four complete matches |
| `toolchain/README.md` | Workshop dependency setup, type-check and browser build commands |
| `reference/README.md` | Factual index of card identities, printings, sets and ruling records |

The destination needs Node 22.13 or newer, npm 10 or newer, and a browser to run the game it builds. The fixture command `node fixtures/verify.mjs` needs no npm install. The toolchain smoke test exercises TypeScript, the React/PixiJS browser bundle and a local WebSocket connection.

## Netrunner reference library

The [competitive decklist index](library/meta-decks/README.md) covers eight years of Standard Worlds. The same collection is bundled with the reference library and Linux scaffold. Use `netrunner-meta-decks.zip` to add just the decklists to an earlier extract.

Open `library/README.md` for the source files, coverage and image lookup conventions. The portable copy, `netrunner-reference.zip`, contains the `library/` and `reference/` directories. Start with `library/nsg/README.md` for Null Signal’s release and format filters and `library/rules/offline.html` for the searchable rulebook. The source inventory records revisions and digests.
