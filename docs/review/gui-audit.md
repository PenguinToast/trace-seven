# GUI audit: Trace Seven against the eight LLM-UI smells

Criteria: [ui-smells-criteria.md](ui-smells-criteria.md), used verbatim. Labels 1–8 below are that file's smell numbers:

| # | Smell |
| - | ----- |
| 1 | Monospace "eyebrows" and tactical furniture |
| 2 | Context leakage in copy and headers |
| 3 | Pulsing badges and fake telemetry |
| 4 | Generic purple / aurora monoculture (gradients where a flat fill works) |
| 5 | "Fingernail" cards and card inception |
| 6 | Emoji and icon over-decoration |
| 7 | Performative marketing copy |
| 8 | The second-order "tasteful AI" trap |
| R | The summary rule only: a motion or flourish that exists to announce craft and fits none of 1–8 |

Severity: **blocker** breaks comprehension or contradicts the product. **smell** costs credibility and should be fixed in this PR. **nit** is fixed only if free.

## Verdict

Trace Seven is not a purple-gradient, emoji-on-every-heading app. Smells 4, 6 and 8 are essentially absent. Smell 7 shows up only as a few redundant hint sentences. Almost all of the damage is **smell 1**, and it has one root cause: `game/ui/base.css:102-108` styles the bare HTML `<small>` element as a monospace, uppercase, letter-spaced, accent-coloured label, and 175 `<small>` elements in 68 files inherit it. One rule change fixes most of the findings below. The second real finding is **smell 2**: an internal difficulty enum is shown to players as a name that contradicts the buttons they just clicked.

Counts are at the bottom of this file, computed from the table.

## How this was run

- Repo: `gavmor/trace-seven` at `81fbd07` (criteria commit on top of `9158931`).
- App: `./play` from the repo root, served at `http://127.0.0.1:4310`. It started and served the built game. Two environment notes:
  - PostgreSQL was not installed. I put the `pgserver` wheel's `initdb`/`postgres`/`psql` (PostgreSQL 16.2) on `PATH` for the `./play` launcher. This lives in the scratch directory, not the repo. The launcher then created its private cluster in `game/.postgres` as documented.
  - Bun on `PATH` is 1.4.0; `game/README.md` asks for 1.4.4. The launcher accepts whatever is on `PATH` and the app ran without problems.
- Browser: Chrome via CDP, 1440×900 desktop viewport, one 390×844 iPhone emulation for the home-screen tip. Computed styles were read in DevTools where cited.
- Accounts: the local server hides account creation because no mail transport is configured (`game/server/auth.ts:29-30`, `game/ui/account/forms.tsx:86`). To reach signed-in screens I inserted a verification row and called `POST /api/register` directly, then granted admin with the SQL in `game/SECURITY.md:85-99`. The account (`auditor`, `auditor@example.test`) is a throwaway in the local database. The account **registration form itself** was therefore not rendered; the sign-in, profile, display-name, password and recovery-key forms were.
- Screenshots: `docs/review/screenshots/`, JPEG q80 (the raw PNGs were 56 MB). File names are referenced as `shot NN` below.
- The page title in the audit browser read `🐴 Trace Seven`. The served HTML is `<title>Trace Seven</title>` (`curl http://127.0.0.1:4310/`) and no source file under `game/` contains that emoji, so it comes from the browser environment, not the app. Not a finding.

### Screens walked

Rendered and screenshotted: Home (guest and signed in), Sign-in dialog, Skirmish setup (+ Guide & decklist dialog), Multiplayer lobby (signed out and in), Create-room dialog, Waiting room, Heist route, Heist optional-bonus dialog, Heist guide, Heist raid table, Safehouse (overview, Contacts, Runners, Collection, Records), Campaign (scene, dialogue, Recap & journal, briefing), Puzzles library, Puzzle table, Deck workshop (+ Import deck dialog), Match history (empty and with a match), Match table (opening hands, Runner turn, ice-encounter decision, Match menu, concede confirm, result), Replay, Learn-to-play dialog, Lesson 1 coaching table, Field guide, Settings, Player profile, Change-password form, Report-a-bug dialog, Release notes, Admin (signed-out gate, Reports, Replays, Live games, Users), Home-screen tip (mobile).

Audited from code only, because the state needs a second player, a mail transport, a server mismatch, or a won raid: table chat (`ui/table/tableTalk.tsx`), card chooser dialogs (`ui/cards/CardChooser.tsx`), shared-replay and replay-file screens (`ui/ReplayFileScreen.tsx`), Update-available notice (`ui/ReleaseNotes.tsx:14-30`), Heist debrief, draft and loadout (`ui/heistDebrief.tsx`, `ui/heistDraft.tsx`, `ui/heistLoadout.tsx`), campaign match results and ending (`ui/table/ending.tsx`), account registration form.

Not audited: narrow and landscape-phone layouts. Those belong to the responsive checks in `game/CHECKS.md`, not to this smell audit.

## Findings

Evidence is `file:line` relative to the repo root, plus screenshots.

### Smell 1 — monospace eyebrows and tactical furniture

| ID | Screen / component | Smell | Evidence (file:line, screenshot) | Severity | Proposed fix | Status |
| -- | ------------------ | ----- | -------------------------------- | -------- | ------------ | ------ |
| A1 | Global `small` style (root cause of most of A2–A16; A3, A12 and A15 have their own uppercase rules) | 1 | `game/ui/base.css:102-108` sets every `<small>` to `credit, Menlo, monospace`, uppercase, `letter-spacing: .1em`, accent colour. 175 `<small>` in 68 files (`grep -rn "<small" game/ui --include=*.tsx`). DevTools computed style on Home: `credit, Menlo, monospace` / `uppercase` / `1.105px` / `11.05px`. Visible in shots 01, 02, 05, 25. | smell | Delete the global rule. Make `small` plain small body text in the UI face, sentence case. Add an opt-in class (for example `.serial`) used only for genuine counters: turn number, `Step 1 / 4`, report IDs, build hashes. Then recheck the per-screen rows below. | fixed (de4cb20): global rule replaced by plain `small`; opt-in `.serial` kept for counters; per-component tracking dropped |
| A2 | Top-bar page title (Skirmish, Multiplayer, Puzzles, Match history, Admin, Safehouse) | 1 | `game/ui/Frame.tsx:166` renders `<small className="context">{title}</small>` in mono caps, then the page's own `<h1>` says the same thing: `game/ui/skirmish.tsx:65`, `game/ui/lobby.tsx:167`, `game/ui/puzzles.tsx:121`, `game/ui/MatchHistory.tsx:198`, `game/ui/AdminScreen.tsx:169`. Shots 02, 07, 13, 14, 32 show "SKIRMISH" twice, "PUZZLES" twice, and so on. | smell | Skip `.context` when the page renders its own `<h1>`. Keep it on table and scene screens, where it is the only title. | fixed (fb158ad): no bar title on Skirmish, Puzzles, History, Multiplayer, Safehouse, admin directory |
| A3 | Home intro line | 1 | `game/ui/Home.tsx:182` ("New to Netrunner?" / "Continue learning") styled by `game/ui/home.css:44-52`: uppercase, `.11em` tracking, mint, above the H1 (its own rule, not covered by A1). Shot 01. | nit | Plain sentence-case line, or drop it; the H1 "Your first run" and the button already say who this is for. | fixed (ab1da73) |
| A4 | Skirmish setup and its deck dialog | 1 | `game/ui/skirmish.tsx:106` "Your deck · Runner" / "AI opponent · Corp"; `game/ui/playDecks.tsx:37,42` "Identity ability", "Game plan"; `game/ui/deckPicker.tsx:52,57,59` "Faction sparring · Anarch", "Opening hand", "Keep in mind". Shots 02, 50. The Corp/Runner toggle and the coloured pane edges already show the side. | smell | Drop the side/role eyebrows. Render "Identity ability", "Game plan", "Opening hand", "Keep in mind" as ordinary sentence-case sub-headings. | fixed (f17efd9) |
| A5 | Heist route and Safehouse headers | 1 | `game/ui/heist.tsx:118` "Heist 01 · Ready to plan" above the H1 "Safehouse"; `game/ui/heistProgress.tsx:74,84` "Your first runner", "First stop · Warehouse"; `game/ui/raidMap.tsx:115` "Raid 2"; `game/ui/heistRoute.tsx:41,136` "Signature", "Loot on win"; `game/ui/heistLoadout.tsx:34` "Criminal · Runner"; `game/ui/heist.tsx:364` "Signature · Starts in hand". Shots 04, 05, 44, 47. | smell | Fold the state into the heading or button ("Plan first raid" already says it). Remove the zero-padded `01` serial-number styling. | fixed (187e3c3): serial line, "Your first Runner", "First stop", runner-picker suffix removed. "Signature", "Loot on win", "Raid N" stay as plain functional labels |
| A6 | Heist optional-bonus dialog | 1 | `game/ui/heistRoute.tsx:145` "Warehouse · Optional bonus" above "Cash or hardware?"; `game/ui/heist.tsx:251` "Opening hand · 5₡". Shot 54. | nit | Covered by A1. Remove the two eyebrows. | fixed via A1: both labels are plain sentence case. Text kept; they carry the credit count and the choice context |
| A7 | Match table: decision panel label | 1 | `game/ui/table/DecisionPanel.tsx:291,311-323` renders "Your decision" / "Your turn" / "Your chance to act" in the eyebrow style; `game/ui/table/EffectChoices.tsx:29` adds "Your decision". On Runner turn (shot 27) the turn is stated four times: the board ribbon "RUNNER TURN", the panel's "YOUR TURN", the log's "TURN 1 · RUNNER", and the "TURN 01" counter. Shots 25, 27, 28. | smell | Keep the ribbon as the one statement of whose turn it is. In the panel, show a heading only when the decision has a question to ask ("Keep these five cards or redraw once?"); drop "Your turn". | fixed (6537b2f): generic "Your turn" / "Your decision" removed; specific labels kept |
| A8 | Match table scenery labels | 1 | `game/ui/table/Arena.tsx:166` "No ice" repeated under each server in mono; `game/ui/table/Arena.tsx:244` "— Runner rig —" decorative rule; `game/ui/table/TurnRibbon.tsx:60-72` "Opening hands" / "Runner turn" dividers; `game/ui/table/ChangeFeedback.tsx:186` "Last change" mini-panel header. Shots 25, 27. | nit | Show absence by absence: no "No ice" text, a dimmed slot instead. Keep the turn ribbon (A7). Replace "— Runner rig —" with nothing or a plain zone label. | deferred: "No ice", "Runner rig" and the Last change panel are board layout; removing them changes how absence reads on the table and needs a playtest. Now plain text via A1 |
| A9 | Dialog eyebrows above dialog titles | 1 | `game/ui/account.tsx:284` "Playing as a guest" above "Sign in" (shot 11); `game/ui/account/player.tsx:108` username in caps above "Player profile", while the top bar already shows it (shots 17, 19); `game/ui/campaign/learning.tsx:82` "0 of 9 lessons complete" above "Learn to play" (shot 22); `game/ui/table/Guide.tsx:92` "Field guide" above "How to play" (shot 23); `game/ui/formatRules.tsx:67` "Format" before "Standard" (shot 37); `game/ui/HomeScreenTip.tsx:43` "Trace Seven" above "More room to play" (shot 57); `game/ui/campaign/journal.tsx:54` "Chapter journal" (shot 40). | smell | Drop the eyebrow, or move the one useful fact into body text ("0 of 9 lessons complete" can sit under the title). Titles can carry the name: "Field guide" instead of "How to play". | fixed (ccb9760) |
| A10 | Waiting room header | 1 | `game/ui/lobby/room.tsx:131-132` prints "Invite only · No spectators" as an eyebrow, and the settings strip directly below prints the same facts again (`game/ui/lobby/RoomSettings.tsx:25`, "Seats: Invite only", "Spectators: Off"). `game/ui/lobby/room.tsx:72` adds "Runner · You". Shot 38. | smell | Remove the eyebrow. The strip is the single source of room settings. | fixed (5a04da5). "Runner · You" seat label kept: it names the seat |
| A11 | Campaign scene chrome | 1 | `game/ui/campaign/campaign.tsx:94` dateline in mono caps; `game/ui/campaign/dialogue.tsx:9,68` a "Narration" label above every narrated line; `game/ui/campaign/mission.tsx:42` "Playing Iara · Runner vs. Dispatch", which repeats the top-right "Playing Iara · Runner" chip. Shots 06, 41, 43. | nit | The dateline is diegetic (a scene slate), so keep it but not in mono caps. Drop the "Narration" label (the serif already marks it) and the repeated "Playing …" line. | partly fixed: caps and mono gone via A1; deferred: "Narration" label and repeated "Playing …" line need dialogue and mission layout edits |
| A12 | Puzzles | 1 | `game/ui/puzzles.tsx:131` "Dec 6 UTC", `:332` "Daily three · 1/3 · …", `:335` "Starting position" in mono caps; `game/ui/puzzles.css:152` uppercase tracked Runner/Corp and difficulty on every card. Shots 07, 48. | nit | Covered by A1; sentence-case the labels. | fixed via A1 and ab1da73 |
| A13 | Safehouse Collection, Records, Runners dialogs | 1 | `game/ui/heistLoot.tsx:127` "Shared kits"; `game/ui/heistArt.tsx:59`; `game/ui/heistRecords.tsx:45,58` "0 heists finished", "Next upgrade · 1/2 signatures"; `game/ui/heistRunners.tsx:53,77,83,118` "1/12 recruited", "Smuggler's kit", "Criminal mastery", "2× in deck". Shots 45, 46, 47. | nit | Covered by A1. | fixed via A1 |
| A14 | Match result | 1 | `game/ui/table/MatchResult.tsx:40,105-107` "Skirmish" and "Turn 1 · Corp wins · Concession" in mono above "DEFEAT"; the body then says "The Runner conceded." again. Shot 31. | nit | Keep "Defeat" plus one plain line ("You conceded on turn 1."). | deferred: replacing the result line means changing how the result detail string is composed (`boundaryHeading`, `winCondition`), which is outcome logic. Now plain text via A1 |
| A15 | Deck workshop header | 1 | `game/ui/decks.tsx:123` "Runner · Anarch" in an uppercase tracked span above the deck name (`game/ui/workshop/style.css:28`, not covered by A1). Shot 08. | nit | Plain faction text beside the identity name. | fixed (ab1da73) |
| A16 | Heist debrief, draft, loadout (code only) | 1 | `game/ui/heistDebrief.tsx:27,41,117` "Heist record", "Your starting equipment", "Safehouse progress"; `game/ui/heistDraft.tsx:28`; `game/ui/heistLoadout.tsx:213`. **No screenshot:** needs a finished raid, not reached in this session. | nit | Covered by A1. | fixed via A1. Code only, not rendered (needs a finished raid) |

### Smell 2 — context leakage

| ID | Screen / component | Smell | Evidence (file:line, screenshot) | Severity | Proposed fix | Status |
| -- | ------------------ | ----- | -------------------------------- | -------- | ------------ | ------ |
| B1 | AI difficulty shown under an internal name | 2 | The server builds the match title as `'Practice • ' + difficulty[level]` (`game/server/solo.ts:156`), where `difficulty = ['Apprentice','Operator','Architect','Adaptive']` (`game/protocol.ts:20`). The top bar then reads "PRACTICE • OPERATOR" on every Skirmish table (shots 25, 27, 28, 31, 33). The mode is called **Skirmish** everywhere else (`game/ui/navigation.ts:23`, `game/ui/skirmish.tsx:65`) and the buttons the player pressed read Easy / Medium / Hard (`game/protocol.ts:21`). Same enum leaks in `game/ui/deckPicker.tsx:116` ("Operator sets up plays", shot 02) and `game/matchSearch.ts:24` via `game/ui/MatchHistory.tsx:79` (History row "Operator · Corp", shot 32). | smell | Show the label the player chose: title "Skirmish · Medium", status "Medium AI sets up plays", history "Medium AI · Corp". Keep Apprentice/Operator/Architect internal. | fixed (a1da944): "Skirmish · Medium", "Medium AI sets up plays", "Medium AI · Corp". Copy only: new matches get the new title, saved matches keep "Practice • …". Seat names on the server stay Apprentice/Operator/Architect |
| B2 | Release notes | 2 | `game/ui/ReleaseNotes.tsx:62-70` shows "Local build", "UI 0d767fd1", "Server started Dec 6, 2026, 9:10 AM" (server and bundle state, not the player's); production shows `Commit <hash>` at `:65`. Shot 15. | nit | Show only "Build #N" and date to players. Put the hash in a tooltip or the admin view. | deferred: the local build and commit line is a deliberate operator view; hiding it is a product decision |
| B3 | Update-available notice (code only) | 2 | `game/ui/ReleaseNotes.tsx:74` "This tab and the server are running different game files. Refresh when you're ready." **No screenshot:** needs a server/bundle mismatch. | nit | "A new version is ready. Refresh when you're ready." | fixed (f8db366) |

### Smell 3 — pulsing badges and fake telemetry

| ID | Screen / component | Smell | Evidence (file:line, screenshot) | Severity | Proposed fix | Status |
| -- | ------------------ | ----- | -------------------------------- | -------- | ------------ | ------ |
| C1 | Connection indicator on every screen | 3 | `game/ui/Frame.tsx:35-37` renders `Connected` as a `<small class="signal">`, with a mint dot carrying `box-shadow: 0 0 15px` (`game/ui/screens.css:51-70`). Computed style confirms the glow; it does not pulse (`animation: none`). It shows permanently in the normal state on every screen: shots 01, 02, 04, 07, 13, 14, 25, 38. The product already treats the label as noise on small screens: `game/ui/frame.css:59-60` hides the "Connected" text on phones and keeps text only for `.off` ("Reconnecting", "Opponent offline"), and `:80` hides the whole normal-state indicator on Home at 360 px and below. | smell | Extend that rule to every width: render nothing (dot and label) when connected; show the ember warning only for `.off`. | fixed (0856c9e): nothing renders when connected; ember warning only for Reconnecting and Opponent offline |
| C2 | "Local NOTES" pill on Home | 3 | `game/ui/ReleaseNotes.tsx:97-104` always shows a status word beside the build label; `Notes` is the default, `New` and `Refresh` are the real states (`game/ui/releases.css:14`). Shot 01. | nit | Show a status word only for `New` and `Refresh`. | fixed (f8db366): status word only for New and Refresh |
| C3 | "Synced" status | 3 | `game/ui/account/player.tsx:12` returns `'Synced'` in the normal case; it appears in the profile dialog ("Synced · 0 saved decks · …", shot 17) and in the account button tooltip (`game/ui/account.tsx:265`). | nit | Show sync state only when it is not fine: "Saving…", "Sync failed", "Offline". | deferred: sync status text is derived in profile logic and also feeds the account tooltip; changing when it shows touches that state |
| C4 | Admin role label | 3 | `game/ui/AdminScreen.tsx:224` prints the role in the eyebrow style on every user row, including the default `player`. Shot 36 shows `ADMIN`. | nit | Show a badge only for `admin`. | fixed (ce54dcd): badge for admins only |
| C5 | Page-change light sweep | R | `game/ui/navigation.css:12-23` (`.navLight`, 0.38 s `pageEdge` sweep) is rendered on every route change (`game/ui/Frame.tsx:171`). It communicates nothing the route change doesn't. Motion only; no static screenshot is possible. | nit | Remove. Keep the opacity fade in `pageIn`. | fixed (3f85c1b): light sweep element and CSS removed |

### Smell 4 — generic palette and gradients

The palette is deliberate: near-black navy, mint (`--mint: #73f5d7`) and ember (`--ember: #ffa46e`) (`game/ui/base.css:48-49`). No indigo or violet token appears in `game/ui` (`grep -rniE "#(6366f1|8b5cf6|7c3aed|a855f7)|violet|indigo|purple" game/ui` returns nothing). No aurora blobs. Gradients remain as chrome.

| ID | Screen / component | Smell | Evidence (file:line, screenshot) | Severity | Proposed fix | Status |
| -- | ------------------ | ----- | -------------------------------- | -------- | ------------ | ------ |
| D1 | Primary buttons and puzzle cards | 4 | `game/ui/base.css:173-174` gives every `button.primary` a `linear-gradient(100deg, var(--c), color-mix(… white 24%))`; computed value confirmed in DevTools. `game/ui/puzzles.css:133` puts a 125° gradient behind every puzzle card. Shots 01, 11, 07. | nit | Flat `var(--c)` fill for buttons; flat `#0b1c29` for cards. | fixed (0576458) |

### Smell 5 — fingernails and card inception

| ID | Screen / component | Smell | Evidence (file:line, screenshot) | Severity | Proposed fix | Status |
| -- | ------------------ | ----- | -------------------------------- | -------- | ------------ | ------ |
| E1 | "Plays ↗" tab on a server card | 5 | `game/ui/table/ChoiceBadge.tsx:21` and `game/ui/table/choiceLinks.css:3` draw an amber pill tab that sits on the top edge of the Archives server. Shot 48. It is functional: `game/README.md` documents it as the "opens a choice" affordance. | nit | Keep the affordance; dock it inside the card's bottom edge so it is not a tab on the border. Confirm with a playtest before changing. | deferred: the audit asks for a playtest before moving a working affordance |
| E2 | Waiting room | 5 | Panel in panel: the room sheet contains a seat card, a dashed seat card, and a bordered settings strip (`game/ui/lobby/room.tsx:72-132`, `game/ui/lobby/RoomSettings.tsx:25`), all inside the page container. Shot 38. | nit | Separate with spacing and rules. Drop the border on the settings strip. | deferred: nit, layout restructure of the waiting room |
| E3 | Puzzle library grid | 5 | `game/ui/puzzles.css:124-138`: eighteen identical bordered, chamfered cards in a rigid three-column grid. Each has distinct art and a real purpose, so this is a judgement call. Shot 07. | nit | A single-column list with a small art thumbnail would scan faster. Not needed for this PR. | deferred: audit says not needed for this PR |
| E4 | Seat panels on the match table | 5 | A "Last change" mini-card is nested inside each seat panel (`game/ui/table/ChangeFeedback.tsx:186`). Shots 27, 28. | nit | Render it as unboxed text under the stats. | deferred: nit, restyles the change feedback panel |

### Smell 6 — emoji and icons

No rows. No emoji in any `game/ui` source string (a Unicode-range grep over `game/ui` returns only `game/ui/deckText.ts:26`, where `★` sits in a regex that strips it, and `game/ui/table/raidGoals.ts:73`, a functional `✓`). Icons come from one in-house SVG set (`game/ui/icons.tsx`) and each has a function.

### Smell 7 — performative copy

A grep for Elevate, Supercharge, Unleash, Streamline, Empower, Seamless, Intuitive, Cutting-edge, Next-generation returns no hits in `game/ui`. The Home, campaign and settings copy is plain. What remains is redundant hint text.

| ID | Screen / component | Smell | Evidence (file:line, screenshot) | Severity | Proposed fix | Status |
| -- | ------------------ | ----- | -------------------------------- | -------- | ------------ | ------ |
| F1 | Lobby empty states | 7 | `game/ui/lobby.tsx:214` "No other rooms yet / Create a room or open an invite to play." sits beside the Create room button; `game/ui/lobby/chat.tsx:34` "Looking for a game? Ask who's free to play." Shot 13. | nit | "No rooms yet." and leave the chat empty. | deferred: nit, empty-state copy; not free |
| F2 | Import deck dialog | 7 | `game/ui/workshop/DeckExchange.tsx:107` placeholder "…or paste an identity and card quantities" repeats the paragraph above it; `:128` "Opens as a new draft. Your saved decks stay intact." sits above a button labelled "Import deck" under the heading "Import deck". Shot 51. | nit | Placeholder: the URL only. Drop the reassurance sentence. | deferred: nit, copy in the import dialog; not free |
| F3 | Permanent hints in match seat panels | 7 | `game/ui/table/ChangeFeedback.tsx:206-209` prints "Select an identity for details" and "Hold a card to read it" in both seat panels for the whole match. Shots 25, 27. | nit | Show once per player (first match or the lesson) and then hide. | deferred: showing hints once per player needs persisted state, which is out of scope |
| F4 | Home-screen tip | 7 | `game/ui/HomeScreenTip.tsx:43-45` "More room to play / Add Trace Seven to your home screen to play without browser bars." Shot 57. | nit | Title "Add to home screen"; the instruction list says the rest. | deferred: title rename only; the "Trace Seven" eyebrow above it went with A9 |

### Smell 8 — second-order "tasteful AI"

The overall look does not match the oatmeal-paper, Fraunces-and-terracotta pattern. The fonts are Barlow and Barlow Condensed (`game/ui/base.css:12-22`) on a dark navy ground.

| ID | Screen / component | Smell | Evidence (file:line, screenshot) | Severity | Proposed fix | Status |
| -- | ------------------ | ----- | -------------------------------- | -------- | ------------ | ------ |
| G1 | Campaign narration | 8 | `game/ui/campaign/dialogue.css:126-129` (Georgia on line 128) sets narrator text in `Georgia, serif`, next to the mono dateline and counters (A11). Shots 06, 40. It is defensible, since it separates narrator from speech, but the system serif is a fallback, not a chosen face. | nit | Keep. If the serif stays, ship a real face for it instead of `Georgia`, or use Barlow italic. | deferred: shipping a real serif face adds a font asset; keeping Georgia is acceptable per the audit |

## Clean

These screens or components passed. Items with a number carry the open finding that applies to a small part of them.

- Settings dialog, shot 16. Plain labels, sliders and checkboxes; no eyebrow, no badge.
- Report-a-bug dialog, shot 21. The privacy line ("The server operator receives your report, page name, build and window size privately.", `game/ui/BugReport.tsx:68`) is a disclosure the player needs, not leakage.
- Match menu, shot 29, and concede confirmation, shot 30.
- Heist guide dialog, shot 55, and the Heist route map itself, shot 04, once A5 is fixed.
- Match history list and filters, shot 32 (but see B1 for the opponent name). Empty state, shot 09.
- Admin dashboard tabs and copy: Reports, Replays, Live games, Users, shots 14, 34, 35, 36 (but see A2, C4).
- Campaign dialogue and briefing layout, shots 41, 43 (but see A11).
- Deck workshop card list and editor, shot 08 (but see A15).
- Puzzle table, lesson coaching panel and its legend, shots 48, 53. `Step 1 / 4` is real progress and a legitimate use of monospace. Gold/blue guidance is explained in one line.
- Match board, hand, run and encounter decision (subroutine choice), shots 25, 27, 28. These are game content.
- Replay controls, shot 33.
- Account forms: display name, password, recovery key (shot 19), sign-in (shot 11). Copy is functional; only the eyebrow (A9) applies.
- Create-room dialog controls, shot 37 (except the "Format" label in A9).
- Home screen composition: art, one primary action, five mode tiles, two text links, shot 01.
- The segmented-control underline in `game/ui/ChoiceGroup.tsx` follows the selected option and tells the player which choice changed. It is a motivated move.

## Out of scope

Ugly or odd, but not named by the criteria. Not fixed in this PR.

1. Large empty areas with low-contrast background art on single-list screens (Admin, History, Multiplayer lobby, shots 09, 13, 14). The content hugs the top and the lower half of the viewport is blank.
2. Disabled buttons drop to `opacity: .44` (`game/ui/base.css:167`), which is hard to read on "Send report" (shot 21). This is a contrast question, not a smell.
3. 11 px monospace for the eyebrow text (`font-size: 11.05px` computed) is small. Fixing A1 removes most of it. Other small-text sizes were not surveyed.
4. The AI opponent is named inconsistently outside B1: "Corp · Operator" on seat panels (shot 25), "Corp · Opponent" in lessons (shot 53), "Operator · Corp" in History (shot 32). A naming pass belongs with the B1 fix.
5. Zero-padded counters ("Turn 00", "Heist 01", chapter "01") are a house style choice. They only become a smell as part of A1/A5.
6. The server only offers account creation when email or Google sign-in is configured. Local `./play` therefore shows no way to register (`game/ui/account/forms.tsx:86`). A product or onboarding question, not a visual one.
7. Responsive layouts (short landscape phones, iPhone Duo) were not part of this pass; see `game/CHECKS.md#responsive-ui-checks`.

## Proposed order for the fix PR

1. A1 (one CSS rule), then re-screenshot and prune A3–A16 rows that disappear.
2. B1, the only copy contradiction a player can see.
3. C1 and A2, which show on every screen.
4. A4, A5, A7, A9, A10 (the remaining `smell` rows).
5. Everything marked `nit` only if the edit is a one-line deletion.

## Counts

34 rows: **0 blocker, 9 smell, 25 nit.** No finding breaks comprehension; B1 is the closest (the product contradicts its own difficulty labels) but the player can still tell what is happening, so it is rated `smell`.

By smell label: 1 × 16, 2 × 3, 3 × 4, 4 × 1, 5 × 4, 6 × 0, 7 × 4, 8 × 1, R × 1.

`smell` rows: A1, A2, A4, A5, A7, A9, A10, B1, C1. Three rows have no screenshot: A16 and B3 need game states not reached in this session, and C5 is motion that a still cannot show. Every other row cites at least one screenshot in `docs/review/screenshots/`.


## Fix results (branch `gui/remove-ui-smells`)

All nine `smell` rows are **fixed**; there are no `blocker` rows. Of the 25 `nit` rows, 11 are fixed, 1 is partly fixed (A11) and 13 are deferred with a reason in the Status column. Status column totals: 20 fixed, 1 partly fixed, 13 deferred (34 rows).

- Commits: one per smell family, listed with `git log main..gui/remove-ui-smells`. Two commits (`ce54dcd`, `f8db366`) carry slightly mixed messages: `ce54dcd` contains only C4 (admin badge), and C2 (release status word) landed in `f8db366` together with B3.
- Diff size: `git diff --shortstat main..HEAD -- game` is 57 files, 84 insertions, 120 deletions. No dependencies were added (`package.json` and the lockfile are untouched).
- Release notes: `game/server/releases.ts` has a new `notesId` (`quieter-labels`) and three bullets, as `AGENTS.md` asks for player-facing changes.
- Before and after: [side-by-side.html](side-by-side.html) and the contact sheets `screens/compare-home-dialogs.png`, `screens/compare-setup-pages.png`, `screens/compare-match.png`. Raw shots are in `screens/before/` (from `main`) and `screens/after/`. Both halves are 1440×900, scroll 0, a fresh guest, the same theme. The two match screens are live games, so the dealt hands differ.
- Checks: `npm run check` (TypeScript and campaign clips) passes after every commit. The local server on port 4310 was rebuilt and restarted for each capture.
- Responsive: this is **not** the full `game/CHECKS.md` walk (68 layouts, Chromium and WebKit). I sampled Chromium emulation at 320×568, 390×844, 844×390, 667×375, 382×580, 594×368, 768×1024 and 1280×600: no horizontal overflow on Home, Skirmish, Puzzles, Safehouse, History, Deck workshop and Campaign, and a started match table fit at 390×844, 844×390, 667×375, 320×568, 382×580 and 1280×600. WebKit, safe-area, fold and hinge layouts, touch input and the mixed-input runs were not exercised.
- Not exercised visually: the signed-in waiting room (A10), the admin directory and user badge (A2, C4), the update notice (B3), the release status word with a real update (C2) and the code-only screens (A16). Their edits are removals or one-line conditions that type-check.
- Known visual caveat: after A1 many component rules still set `color: var(--c)` on `small`, so some labels stay accent-coloured. Only the mono face, caps and tracking were removed.
