# Trace Seven

Trace Seven is an unofficial, local-first Netrunner game for one or two players. The name refers to the strength-seven trace on Scapenet and the seven agenda points needed to win a standard game. Choose **Learn to play** for guided practice or **Begin campaign** to play Second Shift. A solid badge tells you what clicking the card will do. An outlined badge with ↗ opens a choice. Use ⓘ to read the card and see its other plays first.

Choose **Settings → Your card back** or tap the card beside your name in a multiplayer room. **Classic** is the original patterned N. **Trace** uses the new seven. **Orbit** and **Koi** are AI-generated illustrations. This choice syncs to your account and applies to any deck you play. Guests save it in their browser.

Opponents and spectators see your design on your hidden cards. Select the opposing hand or deck to see the other player's design. When you play Corp, your unrezzed cards still show their faces with a striped border. Each player’s choice is recorded when they ready up or start a solo game. To change it in a waiting room, cancel ready first. Changing the preference later leaves current matches and their replays intact. Bots and older matches use Classic.

New to Netrunner? Choose **Learn to play → Start lesson 1**. Find a project in the Corp’s hand and steal it for points. Switch sides in **Protect an agenda** and install Palisade from HQ at **New remote** to create Server 1. Put Offworld Office behind it. In **Get past a barrier**, watch the Corp place ice in front of HQ. Let it stop you, then draw Cleaver, install it and try again. These three guided lessons start with your hand and both scores. Clicks, credits, servers and ice appear when the script introduces them. Select **Corp hand** or **Runner hand** to peek at the other player’s cards. The hand glides into place as each central server draws in from its name. You can act during the reveal. On short screens it sits beside the server. Rewinding restores the earlier view. Hands become private in lesson 4 or as soon as you switch to **Free play**. The optional **What do facedown and rez mean?** example in the field guide shows how the same defense looks to each player.

**Settings → Animation speed** controls board animations, damage and resource readouts, and the pause between solo opponent moves. Choose **Relaxed** for more reading time, **Steady** for the default or **Quick** for the original pace. The preference is saved in this browser and shared across its tabs. A solo move already scheduled keeps its original delay. You can act as soon as it’s your decision. In multiplayer each player controls their own visuals. Replay playback and campaign voices have separate controls.

**Settings → Audio** saves separate levels for music, game effects and campaign voices in this browser. Release the Effects slider to hear a credit gain. Uncheck **Button sounds** to silence interface taps while keeping game effects. The speaker button mutes everything and preserves your levels.

The [original score](ui/audio/score.ts) and [effects](ui/audio/effects.ts) are synthesized locally after a click, tap or key press. Music changes with the scene and picks up during runs. Music and effects soften while someone speaks. Hidden tabs stop scheduling sounds and pause dialogue. [Action cues](ui/audio/table.ts) follow the events and changes visible to your seat. Rapid updates can merge or fade earlier cues. Playing a replay forward uses these same cues. Scrubbing, stepping back and rewinding skip the sounds of past moves.

During a lesson, a gentle gold pulse marks the next move. Blue marks information to watch. Click, tap or press Enter on the gold control to act. Hover, tap or focus a word with a dotted underline for a short definition. Tap elsewhere or press Escape to close it. A solid blue underline on a card name lets you locate it on the board. Server names show both the server and its definition. On touch, tap the name again to return. Neither preview spends an action. On small screens the board pans to the next control. Touch or scroll to take over. **Settings → Reduce motion** keeps the outlines steady, skips the pan and shows the campaign illustrations as stills. Character animation uses WebGL 2. Environmental effects and all game controls work without it.

Learn to play opens with an annotated agenda and a 5–5 tie. Select **Corp scores** or **Runner steals** to see either ending. You can switch between them or start the lesson immediately. This example has no effect on matches or course progress. During guided play, the relevant part of a card appears automatically alongside your move, with the key number or rule in larger type. Select the illustration to explore other parts. Closing it leaves your move untouched. All nine examples are available in **Field guide → How do I read a card?** They cover costs, card types, when an ability happens, what it costs to use it and how to calculate X.

In lesson 4, **Match breakers to ice**, choose two discards from seven cards. Keep at least one Unity (decoder for code gates) and one Carmen (killer for sentries). Use Carmen against Tithe and Cleaver (fracter for barriers) against Palisade on the same run. **Field guide → How do I get past ice?** pairs the three ice types with inspectable cards. In Runner lessons with coaching on, the discard tray warns if your selection leaves no specialist of a type in your rig, grip or stack. Free play lets you proceed. Some AI breakers and cards that recover programs from the heap offer other ways through.

Campaign scenes include [prerecorded AI voices](story/VOICES.md) that play offline. Set the volume in **Settings → Campaign voices** or turn it all the way down for text only. **Auto** leaves time to read documents and stops before a choice or match. **Recap & journal** includes the scene so far, the people you’ve met, and the outcome of each completed match. [Listen to the opening scene](design/second-shift-quiet-opening.mp3).

## Report a bug

Choose **Settings → Report a bug**. At the table you can also use **Match** on desktop, **Menu** on a small screen, or the report button on the result. Describe what you did, what happened and what you expected. Include card names when useful. After sending, you’ll get a report number.

Reports go privately to this server’s operator with the page name, build and window size. In your own game or replay, **Link this match position** is on by default. It records the position you were viewing when you opened the form, even if another move happens while you type. The operator can look up the saved match, including hidden cards. Uncheck it to leave out the match. Spectator links, imported replay files and chat are never attached. Reports don’t extend the recording’s lifetime. See [operator instructions](SECURITY.md#private-bug-reports).

## Start

From the parent workspace, run `./play` and open [the local game](http://127.0.0.1:4310). Keep the process running. Stop it with Ctrl+C. On first launch, `./play` installs dependencies from your configured npm registry. Art, fonts and voices are included. Subsequent builds and play work offline. Requires Bun 1.4.4 for the game server, Node 22.13+ and npm 10+ for development tools, and PostgreSQL. The [launcher](with-bun) uses Bun on your PATH or a local copy in the ignored toolchain cache. It does not download Bun. The launcher starts a private cluster inside `game/.postgres` when `DATABASE_URL` is unset. On a fresh upgrade from SQLite, import the old save before starting a game.

To reinstall and rebuild, run these commands inside `game`.

```sh
npm ci --ignore-scripts --no-audit --no-fund
npm run build
npm run check
npm test
npm start
```

Edit `game/index.html` to change the page shell. The build writes `public/index.html` with the SHA-256 of each JavaScript and CSS bundle in its URL. Browsers can reuse those bundles and content-addressed card art for a year. Changed bundles get new URLs. The page, voice recordings and other unversioned assets revalidate by content hash, so unchanged bytes can be reused across deployments. Account responses use `no-store`.

The [tab icon](public/favicon.svg) matches the header mark. When updating it, export the ICO at 16, 32 and 48 pixels and the Apple touch icon at 180 pixels with a solid background. All three files ship with the game.

Before a Kubernetes replica starts, its init container saves the shipped JavaScript and CSS in PostgreSQL. During a rollout, either replica can serve the exact bundle requested by either version of the page. The last eight distinct versions of each bundle are retained. A request for an expired fingerprint returns a non-cacheable 404.

The lockfile pins npm versions and integrity checksums. Keep the sibling `library` and `reference` directories. The initial handoff and workshop fixtures are separate from this implementation. Gameplay needs no external services or model credentials.

## What’s new

Select **Build #** next to the logo on the home screen to see the connected server’s build number, commit, first live time in your time zone and player-facing changes. **New** stays visible until you open the notes in this browser. **Refresh** appears if the page or its scripts and styles differ from the connected server. Reload when you’re ready. A server-only update leaves your tab alone. Local development shows **Local**, the UI fingerprint and the time the server started.

### Publishing a release

Follow the [repository workflow](../AGENTS.md) and commit tested changes locally. The owner publishes manually. The local `./push` helper is ignored by Git. Pushes that change the game trigger the production workflow.

- Give each new set of highlights a fresh `notesId` in [server/releases.ts](server/releases.ts). Replace the title and bullets with all player-visible changes shipping together. Keep the ID for infrastructure-only rebuilds. The first build that serves an ID publishes its notes verbatim. Subsequent builds with that ID get a timestamp and commit with no notes. Local builds show the authored list directly.
- The [production workflow](../.github/workflows/production.yml) supplies `GAME_RELEASE_NUMBER` and `GAME_COMMIT_SHA` to the tested and shipped image. The existing rules fingerprint remains independent of the release number and browser fingerprint.
- Online migration 3 prepares `game_releases`. In replicated mode the first numbered server to bind its listener records the build just before passing readiness. Its timestamp marks the start of serving, and does not certify that every pod has updated. Restarts keep the original timestamp and highlights. CI builds that never start here leave no entry.
- On connect or reconnect the authenticated game socket reports its own build and up to seven preceding releases. During a rollout or rollback this can differ between replicas. History starts with the first deployment of this feature. Online migration 6 rewrites old cumulative entries once, removing verbatim repeats from the preceding build and keeping the original order and build stamps. The first entry has no earlier baseline. After migration the app reads the stored notes directly. There is no polling or automatic reload.

## Play

On the home screen, **Begin campaign** and **Learn to play** sit above the four game modes. **Deck workshop** and **Match history** are in the footer. **Heist** opens the Safehouse. Start or resume a heist there, inspect permanent unlocks or plan around a signature kit. **Resume** opens your most recent unfinished match outside the heist. Resume a puzzle in **Puzzles**.

- **Learn to play** is one nine-lesson course that teaches both sides of the table. Previous wins still count. The old opening counts toward **Get past a barrier**. **Steal your first agenda** is a new exercise. Unfinished games with the old opening deal can continue in free play. Select **Free play** to take over mid-lesson. Where the script ends before the game does, you make the remaining decisions against the selected AI. The first exercises have short objectives. Finish with a Corp game and a Runner game using the smaller starter decks and a 6-point target. Either game counts toward course completion if you play to a normal ending, win or lose. Standard games go to 7.
- In **Second Shift**, you choose every move from the opening hand onward. New attempts keep the mission setup and shuffle the remaining cards. Chapters 1 and 4 offer a separate practice lesson if you haven’t won on that side. Use Back or **Return to briefing** to pick up where you left off. Open **Deck, strategy & difficulty** before a match or **Hint** at the table. For objective matches, **Match → Show campaign tips** is off by default and independent of lesson tips. Existing guided matches keep their scripts.
- **Story objectives** add ways to win and sometimes ways to lose. Click the gold panel to review them and look for diamonds on the relevant servers. Chapters 8 and 9 are full games as Runner and Corp respectively on every route. They have ordinary opening hands and no story cutoff. Normal Netrunner wins always advance the story. The [chapter guide](story/RULES.md) contains spoilers and simulated match results.

- **Campaign** follows an ambulance crew and the doctor who designed São Paulo’s new rescue ice. Play ten chapters as Iara, a bioroid paramedic and Runner, and Dr. Célia Vale of Haas-Bioroid. You choose a side for the finale. Five decisions change later scenes, decks, opponents and endings. Open **Recap & journal** to catch up, check **Who’s who**, reread scenes, replay a completed mission in practice, or restart the story. During a match, open **Objective** and expand **Story so far**. Lowering difficulty leaves all endings available.
- **[Heist](HEIST.md)** opens in the Safehouse. Inspect your signature kits, contacts and records, or resume a run. Choose a Runner and kit before a random Corp is drawn. Raid two of three sites, scout the Corp’s plan and ice, then edit six deck slots and equip two tools for Headquarters. Each raid ends as soon as you finish its objective. Steal its guarded agenda first to start later jobs with that system installed as hardware, or finish without it for 3 finale credits. Scored, skipped and lost systems become rezzed Corp upgrades you can run and trash. Contact jobs put a trashable upgrade on a central or offer an Audit project to sell or publish. Ordinary raids race the Corp to its fourth point. Relay alone has a two-turn clock. Headquarters is an untimed race to 7. Keep a new signature even on a loss, recruit contacts and unlock higher Security levels.
- **[Puzzles](PUZZLES.md)** opens sixteen one-turn positions. Choose **Expert** for four Runner and two Corp challenges with solutions you can reveal a step at a time. Read the goal and starting information, then play on the normal board. Step back, ask for hints or review a solution. Reopen a puzzle to resume it.
- **Skirmish** opens with a Standard Anarch vs. Haas-Bioroid sparring match. **All decks** opens your deck browser. Use **Change deck** on either seat to compare identity abilities and game plans, or search by faction, ability or a card in the deck. Saved decks without plans show a breakdown and two notable cards. Expand **How to face this deck** for tips against a sparring opponent. Switch sides to play the same matchup from the other seat. Teaching decks come in fixed pairs. Constructed decks can face each other across formats. The server validates each list in its own format.
- **Opponent skill** offers Easy, Medium, Hard and **[Adaptive](ADAPTIVE.md)** in Skirmish and campaign briefings. Select Adaptive and tap its info button for details. Adaptive starts at Medium the first time you play a side, then adjusts in half steps between turns. Runners can also face a gentler Intro Corp. Your last completed Adaptive Skirmish on that side helps set the next starting level. Scripted lessons and puzzles keep their own settings.
- **[Faction sparring](SPARRING.md)** in Skirmish offers one deck per main faction. Choose your faction and the one you want to face. In **Guide & decklist**, hover a card name in the opening plan or list to see the full card. Select it for details. All seven use only System Gateway and Elevation and meet the current Startup and Standard rules. You can play these decks in multiplayer or edit a copy in the workshop.
- **Advanced sparring** adds seven Standard decks with new identities and guides. Try installing the right program mid-run with Arissana or bypassing ice for extra accesses with Mercury. Switch sets to keep the same faction matchup. Choose **All decks** to mix the two sets or face a saved list.
- **[Format rules](FORMATS.md)** are available in the workshop, Skirmish and multiplayer. Select the format name to compare pools, point targets and ban lists. The workshop and Create room use the same guide to choose a format. The workshop distinguishes banned cards from cards outside the pool. Older saved decks remain available to edit. New matches require legal lists.
- **Deck workshop** lets you build from scratch, save unfinished decks, customize a copy or paste a plain text list. Six Worlds decks from the [local collection](../library/meta-decks/README.md) keep their published identities and card counts. The three 2026 lists are Standard. The three 2025 lists use Open NSG because they include cards banned in the bundled Standard format. Drafts and saved copies are separate. The original lists stay intact.
- **Multiplayer** groups games you can resume, rooms you hold a seat in and pending rematches under **Your tables**. **Open seats** shows which side is available in each public room. A second browser profile can join on the same computer. To play from another device, set up [HTTPS hosting](SECURITY.md) and sign in.
- **Match history** for registered players keeps the result, identities, score and progress after the recording expires. You have **90 days after a match ends** to view the board, rewind or download a replay. Unfinished matches do not expire. Browse 30 matches per page. Status filters and searches by identity, opponent, result or mode cover your whole history. Public servers allow 2,000 unexpired matches per player, including up to 16 unfinished games. Expired results take no slots. **Resume** opens an unfinished game. **Result** shows how it ended. Select the decisive card to read its rules. **Final board** lets you inspect the table, open the match log or step back with **Previous move**.
- **Replay** starts at the opening deal. Step with the arrow keys, play at ½× to 4× speed or open **Moves** to jump by turn. **Points** shows all moves that gained agenda points. Select it again to return to the turn you were browsing. Play and Next use the live board animations and sounds. Playback speed scales the animations, and Play gives longer effects time to finish. You can pause or step at any time. Scrubbing, jumping or stepping back cancels ongoing effects and shows the recorded position immediately. Use **Corp**, **Runner** or **Both** to change perspective without losing your place. **Export replay** beside a finished match or under **Moves** saves the selected perspective as compressed JSON (`.json.gz`) or plain JSON. Browsers without gzip support use plain JSON. Both players must agree before either can see or export the opponent’s perspective or the complete board. Heist prep jobs allow only Runner view. All other solo replays offer all three views. Sharing cannot be withdrawn.
- **Match history → Import replay** opens a downloaded file in the same player, even after the server copy expires. Files open locally, only for viewing. Closing the file or reloading the page leaves history and account progress unchanged. Anyone with the file can read the private information in the saved perspective. See [replay format and retention](REPLAY.md).

### Building a deck

Choose **New** and a side. Compare identities by ability, faction, minimum deck size and influence limit. Search for a mechanic like `tags`, or try `size=40` or `influence=17`. Select the artwork to inspect an identity, or select its name to choose it. Leave the deck name blank to use the identity’s name.

New decks default to Standard. When you come from a multiplayer room, the new deck takes your seat’s side and the room’s constructed format. **Decks** searches saved and bundled lists by name, identity, faction or format. Use the pencil or the arrows under the deck name to edit the deck and browse identities. Select the format to compare card pools and bans. Changing the identity or format keeps your cards and flags anything you can’t play.

Open **⋯** beside a saved deck in **Decks** or next to the open deck’s name. **Rename** saves only the name. **Duplicate** copies the saved list from the library or includes the current edits from the workshop. **Delete** asks for confirmation. Deleting the open deck keeps unsaved edits as a draft, or switches to a sparring deck on the same side if there are no edits. Matches and replays keep their own copies. Bundled decks offer a copy button and always keep their originals.

Browse cards for your side and format. **Sort** starts with your faction first, or the best match when you search. You can also order by name or lowest cost. Search combines names, alternate faces, rules text, types, factions and sets. Try `criminal decoder`, `event "gain 9 credits"` or `agenda points=2`. Numeric comparisons also work for cost, strength, advancement, influence, MU and trash cost. Press `/` to focus catalog search, Enter to inspect the first result and Escape to clear. The info icon beside the search opens examples. In **Filters**, the count beside each faction, subtype and set reflects your search and other filters. You can also browse the entire catalog, including the other side. Searching for an ineligible card by name on your side shows the reason.

Tap a card for details and rulings. Hover or hold to enlarge it. Adjust quantities in the deck, catalog or card details. In the compact decklist, each colored dot beside an out-of-faction card counts one influence per copy. Select the totals for deckbuilding rules and any issues. A draft can exceed the influence budget or lack cards or agenda points. **Test** saves the current legal deck and selects it in Skirmish. When switching away from unsaved edits, choose whether to save, discard or keep editing.

### Playing another person

Choose **Create room**, your side and a format. Rooms default to Standard and invite-only. Send the link from **Copy invite** or use **Show code** if the clipboard is unavailable. The other player can open the link directly or paste the link or code into Multiplayer. Viewing a room does not claim a seat. Select **Join as Corp** or **Join as Runner**.

**First game** assigns preset decks and plays to 6 points. **Boosted starter** assigns larger preset decks and plays to 7. In other formats, **Choose deck** shows your legal decks with each identity’s ability and a game plan or summary. Select the artwork or a card named in the plan to inspect it. **Use** selects the deck. Your opponent can’t see your choice in the room. The match begins when both players select **Ready**. Changing your deck or side cancels readiness. **All rooms** keeps your seat and readiness. **Leave seat** frees it. If you are alone, **Close room** also invalidates the invite.

Seats and readiness survive disconnects. Return with the same account. During play you can see when your opponent is offline and use **Chat** to discuss a move. Chat stays open on the result screen. A rematch offer specifies whether to keep or swap sides. Accepting reopens the room, closes the old chat and rewind, and requires both players to ready up again. Staying on the same side keeps your deck. Switching gives you the preset for the new side or asks you to choose a new deck. You never inherit your opponent’s list.

### Watch a match

In Create room, **Spectators** defaults to **None**. Choose **Public cards** to show only public information, or **+ Full-info link** to also allow a separate link that reveals private cards. Both players accept the setting when they ready up. Open **Spectators** at the table to copy a watch link, revoke the full-info link or close viewing. Public games with spectators appear under **Multiplayer → Watch live**. Invite-only games stay unlisted.

Use **Flip** to turn the board around. With the full-info link, choose **Corp**, **Runner** or **Both**. In Both, inspect either deck to see its draw order. Spectators can follow the log for their selected perspective. They cannot play, read chat or vote. A watch link also opens the final board until viewing closes or the players agree to a rematch.

Anyone who receives the full-info link can see secrets, including a player using a second account. Use public cards only for competitive games. See [Live spectators](SECURITY.md#live-spectators) for what each link shares.

### Controls and timing

When an effect asks for a group of cards, tap the cards to select them. Tap a selected card or its name again to remove it. When ordering the top of R&D, tap two cards to swap them, drag a numbered handle to move one, or use the arrows. Check the highlighted confirmation for the count and any credit return. **View board** keeps your selection, including any changes to the top of R&D. Each confirmation applies to one instruction. Payments and reactions between instructions remain separate. See the [multi-step card walkthroughs](CHOICE_AUDIT.md).

Drag a run event from your grip or an installed card like **Conduit** onto a highlighted server. The ribbon previews the run privately. Once you play, both players can see which card started the run, the current server and a reminder of the effect. Hover over the name or tap it for the full card. You can still click to play or use **Inspect** and select a highlighted server.

During a run, tap the ability named in the timing panel to review it without paying. Other legal abilities stay available on the board. When both cards are visible, a brief trail connects the rig card to the ice. Secret bids reveal together with the outcome. During a breach, check the current location and costs, and the result of the previous access. Paid choices can show your pool balance after payment when no other source can cover the cost. A missed steal in Archives appears in **Recent changes** even when play continues automatically. See the [run and access walkthroughs](RUN_AUDIT.md).

For other plays, drag a Runner card to the rig, an ice-hosted program onto highlighted ice, a Corp operation onto the play area, or a Corp install to a server or **New remote**. Use the server’s **Trash installed…** tab to review optional removals. On touch, start by dragging upward. Hold near the edge of a crowded row to scroll. Release outside a highlighted destination or press Escape to cancel.

A shortcut can choose the first destination immediately after playing. Extra fees, reactions, guided choices and later runs still have their own prompts. When a play and its destination are separate decisions, they remain separate in replay and rewind. Discards and required replacements keep their confirmation steps.

On a small screen, **Menu** in the match controls replaces the top bar and **Match** button. It includes navigation, connection status, settings, the field guide and match controls. In short landscape windows, **Servers**, **Rig** and **Grip** or **HQ** move the board without making a play. Replays and results keep the top bar. On narrow screens the deck workshop keeps your place when you switch between **My deck** and **Catalog**. Split displays use separate panes when the browser reports a hinge.

Both identities, agenda points, credits, clicks, tags, memory and bad publicity are visible during play. Tap an identity for its actions or the arrow beside it to expand player details and piles. Tap a hand count or score to inspect those cards directly. When the identity is named after its faction, the panel uses the distinguishing name, such as **Precision Design**. In the campaign, the character’s name appears separately.

Hover over, focus or tap credits, clicks or a status badge for its meaning and current value. The **crosshair** counts Runner tags, the **memory chip** shows units used out of total capacity, and the **warning triangle** counts Corp bad publicity. The same chip appears below the install cost on programs like Conduit and next to the extra memory on consoles like Pantograph. The first guided lessons hide unused badges. **Search the Corp’s deck** introduces memory when you install programs. **Catch a tagged Runner** teaches how the Corp can trash a resource and deal lethal damage. In **Cover your tracks**, face the same ice from the other side. The badges are always available in regular play and the field guide explains all three. Hover, focus or press and hold the hand, deck, discard or score to learn the rules and read the current count. Click, tap or press Enter to open it.

On touchscreens, press and hold a card or a linked title to read the full card and its visible counters. Lift your finger to read, then tap anywhere to close without making a play. You can also use this gesture in a pile, the score area or the match log. A quick tap still uses the normal card action.

The Corp panel uses the same symbols and colors as the central servers. The orange skyline marks **HQ** (hand), the blue flask **R&D** (deck), and the violet drawers **Archives** (discard pile).

**Purge** dims and shows 0 when no installed card has virus counters and no active ability would trigger. It stays selectable. The basic action still costs 3 clicks and counts as a purge that turn. The same cue applies when Mavirus or Cyberdex Sandbox offers a free purge.

Select **R&D** on the Corp board or the deck count in your player details to see what’s left in R&D or the Runner’s stack. Hover over a title to preview it, or tap to read its rules. While choosing a server, Shift-click R&D or use the deck count to inspect without making a play. **Inspect ice & root** shows the cards installed at R&D separately.

Watch the lines below each player for the source and amount of credit and tag changes. For example, Sure Gamble shows **−5₡ +9₡**. **Held** means credits on a card. **Run** means temporary bad publicity credits. A tag removal can appear under the Runner even when a Corp card paid for an ability with the tag. Tap either readout for **Recent changes** from both sides, including the card that supplied a payment. Hover over or select a linked source for its rules.

Automatic payments use temporary run credits, the initiating run event, other eligible cards and finally your pool. **Match → Choose credit sources manually** lets you divide a cost differently. See how much each choice assigns, what remains and whether emptying a source trashes it. The game pays a forced remainder automatically. On a small screen, tap **Recent changes** to see the full split.

Tap the stacked-card badge on a host to see its contents. The tray distinguishes installed cards from cards held for later and names the immediate host of each nested card. You can inspect or play a card where it sits. Matryoshka shows faceup copies out of the total. See the [hosting and payment walkthroughs](HOSTING_AUDIT.md).

Each player's **Last change** shows effects from one decision. Its highlight fades, but the source and outcome stay together until something else affects that player. Passing or changing only the opponent’s side leaves it in place. On compact boards a history icon or a count of additional effects replaces the heading. **Recent changes** keeps the latest 20 visible decisions since opening the table or rewinding, plus any older entries still shown on either player’s panel. Replays show only the selected decision. Older recordings may show only the balance change. Damage identifies the exact cards lost even when a card returns to the grip during the same play. A replay made before these details were recorded still shows the board and match log. It may lack a damage animation or a named cause of flatline.

Scored and stolen agendas flip and fly into the recipient’s score tray. On compact boards the flight ends at the **three-hexagon score** button, which opens the score area. On a points win it lands on the decisive card in the result. An immediate card choice shows a smaller reveal inside the picker. The readout gives the agenda’s value when it entered the score area, including **0 points**. Later point changes appear separately. If several agendas arrive in one update, the latest one flies and **Recent changes** lists each award.

Cards, piles, stats and objectives highlight as they change. You can act immediately or use **Reduce motion** to read the same changes without animation. See [the feedback audit](CHECKS.md#following-a-play) for coverage and limits.

At the start of each turn, two lights sweep toward the turn label. The active player’s identity and available clicks light up together. The ring around the portrait stays until the turn ends, even when the opponent has a chance to act. On narrow screens the identity name takes the portrait’s place. With **Reduce motion**, the highlight changes sides immediately.

An event or operation rises from your hand. When your opponent plays from a hidden hand, a card back flips faceup from HQ or the grip indicator. After the effect finishes, the card flies to Archives or the Heap. If it leaves the game, two violet lines close over it and light up **Removed**. You can keep playing during the reveal. **Recent changes** records the destination even if you interrupt the animation or use **Reduce motion**.

Select **Removed**, **Resolving** or **Set aside** on either player’s panel to inspect those cards. A card can stay under **Resolving** through a choice or a run. A removal cost takes effect before the choice. Compact panels show an icon and count for one pile. Expand the panel to see all the names and counts. Older recordings may group these cards under **Other**.

When a run starts, a trail leads from the Runner’s identity or the visible card that started the run to the diamond beside the attacked server. If the card is out of view, the trail starts at the Runner’s identity. The diamond shows your position immediately and moves toward the root as you pass ice. **Reduce motion** keeps the position visible and skips the trail.

During a **trace**, the panel names the card, shows what happens on success and compares Corp trace strength with Runner link. The Corp spends first. Use the stepper or choose an amount, then confirm. As Runner, **Match** spends the minimum needed to tie. Ties go to the Runner. **Accept trace** spends nothing, and **Other amount…** lets you choose a different legal payment. A striped bar previews the boost. The credits left include eligible card and run credits. Manual credit-source choices still apply.

Amber brackets close on the Runner when a trace succeeds. They open and the beam retracts in mint when the Runner evades. **Last change** and **Match log** show the result and both totals. Play can continue immediately. Forward replay uses the same effects when the recording includes trace data.

Some Runner cards identify a **mark**. The first time this happens each turn, the game picks HQ, R&D or Archives at random. Both players see a crosshair settle into a pink **MARK** tab by the server name. It stays there for the rest of the turn, even while you run another server. With **Reduce motion**, the tab appears immediately. Read the card that uses the mark to see what it does.

On a successful run, the trail lights up the root before the normal breach. The marker clears quietly after access. Jacking out sends it back toward the Runner. Ice that ends the run flashes and breaks the marker apart. Other effects can end runs too. **Last change** names the stopping card when it’s public. Prevented stops leave the run in progress. You can act throughout these animations.

Drawing one card flips it straight into your hand. A larger draw shows the full cards together, with their names underneath. They form two rows when there’s room for larger cards that way. A crowded hand shifts sideways to show the new cards. They settle in hand order, with the rightmost card on top. Hover over a neighbor to bring it forward. Look for the short mark along each new card’s top edge or select its name in **Recent changes** to read it again. These cues also work with reduced motion. Your opponent sees the count and card backs.

When a card is trashed, a line cuts across it and glowing strips travel to Archives or the Heap. If the pile is out of view, a label marks the destination. You can inspect the pile or act immediately. **Recent changes** keeps the result, including the card’s name if you’re allowed to see it.

When the Runner takes damage, both players see the amount after prevention, the damage type, the source when disclosed, and cards trashed from the grip. Core damage also shows the reduction to the hand limit. Rapid hits appear together. Play can continue immediately. **Settings → Reduce motion** keeps the summary still, and **Match log** keeps the individual hits after it fades. The Runner can try it in **Puzzles → Scar Tissue** by playing Finality.

The [inspector](ui/table/DeckInspector.tsx) counts copies from your starting list and the current seat view. It follows returns, both score areas and hosted cards. Your opponent sees the pile size and card back. If your visible cards cannot account for the total, the breakdown is withheld. Only the complete-board replay shows draw order.

An installed card marked **◆ Run R&D** or another ◆ action uses its single click ability immediately. **Search the Corp’s deck** starts with a basic run by selecting R&D. After any successful R&D run ends, you can add a virus counter to Conduit. Select Conduit in your rig to start a run that accesses an extra card for each counter on that copy at breach. You keep the counters. The lesson hands control to you as you encounter Whitespace on that second run.

With the Runner tagged, select **Trash** on their installed resource to review the Corp action. Confirm to spend 1 click and 2 credits. The Runner keeps the tag.

While your opponent plays, the decision panel shows the side and remaining clicks. During a run it shows the attacked server and step, with the current ice and its subroutines when visible. You can still inspect cards, open the log or hold priority.

Open **Match log** or press **L** to see events in play order, search or select a turn. **Highlights** shows agenda events, damage, tags and results. **Full turn** shows the events around a search result or highlight. Tag removals identify the acting side and public source. A plain “Runner loses 1 tag” in an older log gives no information about who removed it. Hover over a card name for a preview or select it for rules. Consecutive identical events show a repeat count. In Replay, the sidebar fills the available space with events through the selected move. Pause and scroll up to read earlier events. Moving to another step brings its latest event into view. The full Match log stops at the same move. Older recordings may omit events that exceeded their 18-line window in a single move or repeated without changing that window.

Matching faceup cards in the Runner’s rig share a compact stack. Hover an exposed strip or move keyboard focus to it to bring that copy to the front. Its action label stays full size, so the next card can cover the end until you lift it. Each strip keeps its own counters and click or drag target as you move across the stack. On touch, hold for the full card and action, or tap once to play. **#1**, **#2** and so on identify the current copies in rig order, including in trigger order, card choices and payments. Numbers update when a copy leaves. Cards hosting other cards stay full size.

Undefended remotes with a single matching faceup card also line up together, even when other servers were created between them. The group shares one **No ice** heading. Hover or focus a card to lift it, just as in the rig. Each server keeps its own number, run action, install target and counters. Facedown cards stay separate, even on the Corp’s board. Adding ice, another card to the root or hosted cards returns the server to its own column. Goals and marked servers stay separate. Stack changes animate in place, with no extra step before you can act. Open **Match → Stack matching rig cards and undefended faceup remotes** to turn grouping off. The preference is local to your browser. **Reduce motion** skips the transitions.

Cards in a server root overlap from left to right in their existing order, with the newest normally on the right. Move the pointer across the root or down a stack of ice to bring each card to the front. Tab through the cards to do the same with the keyboard. Each exposed strip stays in place for actions and access choices. Pause over a visible card to read it at full size, or tap ⓘ to inspect it without taking its action. As specified in [NSG rule 4.6.6f](https://rules.nullsignal.games/), placement does not identify a hidden card’s type.

Server tabs sit on the edge facing the Runner. The tabs can come and go without resizing the server. **Run** becomes **Running** on the attacked server. Prices use the printed credit gem. On the board, diamonds track clicks. A clock on a printed card costs a click. Click or drop on the install price to keep existing cards when legal. Use the separate **Trash installed ice…** or **Trash installed root cards…** button to choose what to remove.

Click a priced card in hand to play or install it. Drag to the rig or a server, or select a Corp install and tap its destination. Destructive replacements ask for confirmation. As Runner, click anywhere on a server marked **Run**, including its ice and root. Press **R** to focus a server, use the arrow keys to move and Enter to run. Hover or hold a keyword in a selectable subroutine for its definition. Tap the **info** button on the right for the whole line. A short tap on the line still selects it. Click a breaker marked **Break all** to match strength and break every remaining subroutine.

To leave some subroutines unbroken, select numbered rows in the encounter panel. Select a row again to remove it, or use **Clear** or Escape to cancel. If four or more are live and one ability can cover them, **Select all** lets you uncheck the ones to leave. Selecting rows spends nothing. Choose a source at the displayed price or click its marked card on the board. Credit-funded breakers include the required boosts. Other offers show their click, counter or trash cost. If two abilities on the same card can pay, choose between them in the panel.

When you install a card, its action label and counters appear as it lands. With one-click actions on, you can advance a newly installed agenda by clicking its landing spot, even while it is in flight. Rapid clicks can keep advancing. Scoring requires a fresh click. Cards in the hand and rig glide into their new positions, and pressing a moving row holds it steady.

When **Advance** and **Rez** are the two available plays, the default click advances the card facedown. Select ⓘ to see both options. With one-click plays off, select **Advance / Rez** to open the same panel. Rezzing an ambush asset always requires choosing **Rez** in the panel, even after the last click. An installed **Urtica Cipher** works while facedown. Each advance costs 1 click and 1 credit, and adds 1 to the 2 net damage it does on access.

When the Corp rezzes ice, it flips in place and the live subroutines light up. Breaking sends a signal from the visible source to the ice and marks the broken rows with **×**. A **✓** on a resolved row means it fired. The Runner’s **Recent changes** lists the source, numbered targets and outcome, even after passing the ice. Reduce motion keeps the marks and readout. The next decision is available immediately.

When unbroken subroutines fire, **Cascade** shows their order and distinguishes broken, pending and skipped instructions. It shows actual damage, tags, changes to the main credit pool and whether a subroutine ended the run. A choice pauses the resolution on the current row. The panel shows the innermost active or latest completed resolution. Open **Recent changes** to review completed ones, including effects that fire other ice. With Reduce motion the same rows appear without the sweep.

The engine resolves each activation separately. If the encounter changes, the shortcut may stop early. Use another ability or choose **Let subroutines fire** when ready. The selected rows resolve in their displayed order. For a different order, unusual boosts or a split between sources, use separate selections or inspect a card to activate it manually. Specialty abilities with mixed or counter costs offer one activation at a time and may require raising strength manually first.

During a breach, a scan connects the visible server to the accessed card. Only the illustration animates. The title, rules and legal actions are available immediately. Select the art to inspect the full card. On the smallest lesson screens, **Read ↗** opens the printed rules while the lesson explains the move. Multiple accesses are numbered within each breach. **Same title** marks consecutive matches. The number available can change as effects resolve. Archives and restricted accesses show the current number without a total.

Open Archives when it shows **Plays**. Eligible discards appear first, with their current price. The discard buttons on the player panels open Archives or the Heap even when clicking the server would run or install there. Use ⓘ, Shift-click or right-click to inspect a card without playing it. Inspect a breaker to boost it or choose individual breaks. Solid badges take the named action. Outlined badges with ↗ open a choice or a review. **Score / Advance** lets you score or keep advancing. **Install / Expend** lets you choose a server or reveal and trash the card from HQ for its printed ability. On desktop, ⓘ appears on hover or keyboard focus. It stays visible when a shortcut has other plays and on touch screens. Cards with nothing to play open for inspection directly. Back from inspecting a playable card in a pile returns to the pile. Open **Match** to turn off one-click actions, view the log or concede. The **open book** opens the field guide. Tab and Enter work throughout the table. Escape backs out of a selection.

At your hand limit, end the turn normally. Above the limit, your hand spreads out. Mark the cards to discard and confirm once. Click a marked card again to keep it, or clear all new marks with ↺ or Escape in the hand. You can inspect each copy before committing. **Discard & end turn** combines both decisions when the order is safe. If an effect can intervene, end the action phase first and choose from the resulting hand. Rewind treats a confirmed set as one decision.

From the Corp seat, Archives, R&D and HQ run left to right. From either seat the ice nearest the Runner is the first they approach. Each central has a distinct border even with upgrades installed. A striped edge and a crossed-out eye mark a facedown card whose art you can see, including your own discards in Archives. A faceup agenda doesn’t need to be rezzed.

When you install in **New remote**, the frame grows from the target you selected. The neighboring servers and hand glide into place. When the last card leaves a remote, its empty outline briefly fades. You can choose another install before the board settles.

During a run, follow the mint arrow along the attacked server. It points toward the root from either seat. The next ice is outlined and ice behind the Runner fades. When you can continue or jack out, the arrow is already past the ice you just passed. It moves to the root when the Runner reaches the server. With reduced motion, the arrow steps straight to each position.

Ice makes a quarter-turn as it slides into position. Cards in the root, hardware and resources slide in upright. The Runner sees the same back and motion for every hidden root card. Programs assemble in the rig, with their strength and counters appearing as they land. You can inspect a card or make your next play immediately. If your new card is offscreen, the board brings it into view unless a run, lesson or pending choice takes priority. **Recent changes** also describes offscreen and hosted installs.

Click or drop on **Add** or an existing card at the server to install and keep everything already there. A normal ice install adds the outermost layer. Click or drop on **Trash installed ice…** or **Trash installed root cards…** to review the cards already at that server. Nothing is trashed until you confirm. If a card effect supplies the server, pick the incoming card to keep everything, or first check **Choose installed cards to trash**. Cards that allow optional trashing then show **Review…**. That setting lasts for this choice only.

The review shows the incoming card separately. A conflicting asset, agenda or region is marked **Required** and you must confirm before replacing it. If you can’t afford to keep all the ice, choose which layers to trash to lower the price. Optional removals always start unselected. Canceling leaves the current choice open.

Scored cards appear under each points bar when space allows. The tray and full score area put ongoing effects first, then ordinary and spent cards. Each group shows the newest arrivals first. On a crowded board a selected card or available play can take a visible slot. Hover to read an agenda and its counters. With one-click actions enabled, a solid badge such as **Draw 4** spends an agenda counter. **Forfeit ↗** and **Recover ↗** always open the panel first. Click the points bar to open the complete score area. **Ready** means a card you can use or select is out of view.

The blue shield shows current strength, including zero. Colored symbols count power, viruses, hosted credits, advancement, agenda and bad publicity counters. Stacked cards indicate how many cards are hosted. Hover to read the current values beneath the enlarged card, or use ⓘ to inspect it on touchscreens. A card back shows only public information. Open the **field guide** for the symbol key.

When a counter changes, the card’s edges light up and a signed number appears beside the new total. For advancement, a trail leads from the credit pool or the card that supplied the counters. If a played operation has faded, the trail starts at its name in **Recent changes**. **+2** means two counters were added together. **+1 ×3** means three successive increases of one. You can click repeatedly while the card shows **Advance** with a price. Score takes a separate click. **Recent changes** keeps the individual decisions, including with reduced motion.

When an effect offers cards outside the board, a chooser opens with the eligible copies. Choose a card directly, use ⓘ to read it, or select **View board** to look around without declining. **Choose a card** returns to the list. Long lists can be filtered by name, location, type or subtype. Hovering over a visible card, including one in a pile or search result, loads its full-size face.

**Your chance to act** appears at a pause for abilities. Hover or tap it to see the timing rule and what comes next. Choosing the next step, such as **Start turn**, passes without spending a click. Both players must pass in a row to move on. Turn-start effects resolve before the Corp draws a card for free.

**Timing** sets private preferences for nine paid ability windows, grouped by turn and run. Settings that override Smart are highlighted. Smart skips routine choices until they’re likely to matter. It remembers passes between opposing clicks and skips repeats of a declined effect during a full break. Unresolved subroutines, jack-out decisions and facedown cards on the attacked server still get stops. Selecting a card shows its other available plays.

When abilities trigger together, Smart handles known independent effects and abilities that can do nothing. For example, Project Ingatan gets its counters before Precision Design offers to return a card to HQ. You still choose the card or decline. If an ability could supply a missing target, change a cost or affect what you learn, the game can ask which to resolve first. **Timing → Stop at all windows** gives you every ordering choice. Rewind to before the triggering play to try a different order.

When several abilities start a turn, use **Edit order** to drag them into sequence, or pick them one by one. **Repeat last order** uses the sequence you actually played in this match. **Review order** flags new, missing or changed abilities. Choices and payments stay live. During your next prompt, **Stop order** leaves the current ability open and clears any unsubmitted picks.

In a busy turn-start menu, **Collect** resolves the listed fixed payouts next. **Pick one** lets you choose an individual copy instead. Check effects like Bladderwort before collecting. You can tap an effect in the list or the corresponding card on the board. During a nested choice, expand **Pending** to see what remains. The [trigger walkthroughs](REACTION_AUDIT.md) include a turn with 16 abilities.

**Choose what resolves next** names the triggering moment and gives an effect or printed card excerpt for each option. Select the row or a card marked **Resolve** to start that ability. Use the info button to inspect the card. During a nested choice, **Pending** reminds you of remaining abilities you’ve already seen. They’re rechecked as the board changes.

Both seats see the incoming damage, grip size and flatline risk during prevention. The amount updates after each ability. Full prevention gets a receipt and a soft sound. Only damage that gets through animates as a hit. See the [trigger and prevention walkthroughs](REACTION_AUDIT.md).

For an unusual play, such as trashing a grip card to Audrey before access or rezzing Rime early, select **Pause next (H)**. A check mark means the pause is set. Select it again to cancel. To pause at a specific window, choose **If able** or **Always**. If able pauses for any legal play. Always pauses even with no plays. **Pass** skips that window, including rez, score and break opportunities. **Stop at all windows** includes more granular choices. **Choose credit sources** in Match lets you allocate payments manually. Automatic payment prefers eligible temporary and hosted credits.

**Undo** immediately reverses an eligible credit or advance. In **Rewind**, select the first decision to undo. Play resumes just before that decision. Jump to a turn or your last decision and check which moves will stay. Opponent rows show only consequences from your own match log. In multiplayer, either seat may ask, play pauses and the opponent must agree. **Chat** stays open while you decide and keeps the latest 64 messages. The proposer can cancel without losing the current position. In solo play, rewinding restores earlier AI observations. Timing settings roll back too. Set the relevant window to If able or Always before repeating a move. Neither player can forget a revealed card.

**Rewind** is also on the Victory, Defeat, campaign and lesson result screens. Confirming it clears the result and reopens the same match. In multiplayer, the result stands until both players agree. Reopening clears any outstanding votes to share or rematch. Once both players share the full replay or agree to a rematch, rewind closes for that match. Rewinding an old campaign match leaves story choices and chapter progress already confirmed with **Continue story** intact.

### Saving and privacy

Guests can play Second Shift, Learn to play, Heist, Skirmish and Puzzles. Sign in for multiplayer, spectating or bug reports. The server runs the rules and AI and saves each new guest game for **30 days after its last move**. When it expires, the board, result and any lesson or puzzle credit from that game disappear. Guest games started before this change keep their original deadlines. Campaign choices, completed heist records, signature unlocks, saved decks and your card back stay in this browser. Return to the same site and browser profile to resume. Clearing site data or closing a private browsing session loses access to guest saves.

To take your guest progress to another browser, create an account in the browser where you played, using email or Google. Your new account keeps your remaining matches, decks, card back and campaign progress. Signing in to an existing account opens that account’s own history.

To create an account, enter your email and open the verification message within 30 minutes. Confirm the address in the game, then choose a password and display name. Sign in with your email and password afterward. Display names are visible to other players, unique across the server without regard to case, and editable in **Player profile**. Renaming preserves your matches and saves.

You can also choose **Continue with Google**. A new player chooses a display name and can set a password later in **Player profile**. To link Google to an existing account for the first time, enter the current Trace Seven password. If you used a private gateway, sign in there and set a password first. Google accounts using a third-party mailbox outside Google Workspace also need a fresh email verification on first use.

Both public addresses share player profiles, synced decks, tables and game history. Sign in separately on each address with your usual email and password or Google account. You can paste an invite or spectator link from either address into the Multiplayer lobby on the one you use. Guest sessions, unfinished drafts and pending edits stay in the browser under the address where you made them.

Save your recovery key somewhere private. Recovery unlinks Google. Use **Sign out all devices** in Player profile to end every Trace Seven session. To set your first password, sign in again if more than five minutes have passed. Password changes and recovery replace the key and sign out other devices. Saved decks, heist collections and campaign choices sync to the same server. Non-conflicting edits merge. Review conflicting changes in **Player profile**. Wait for **Synced** before closing the tab. Audio and accessibility settings stay on the device.

After a game update, an unfinished match can continue if the current rules can reproduce its earlier decisions. New saves remember which play you chose and when the game paused or passed, even if the buttons move or their labels change. Smart applies the current timing preferences to new moves. If the server can’t safely continue, the recorded board, log and history stay available. Try **Rewind** to an earlier decision or start a new match. Completed replays use the recorded views and still respect both players’ sharing choices.

### PostgreSQL and backups

The local launcher needs the PostgreSQL command-line tools on the path and a regular Unix user. It uses peer authentication and a private Unix socket. The game connects as a non-superuser. The database keeps running after the game stops. Run `./postgres status` or `./postgres stop` inside `game`. Alternatively set `DATABASE_URL` to a dedicated PostgreSQL database where the game can create tables. `TEST_DATABASE_URL` can point tests at a separate database with permission to create temporary schemas. Local standalone play and the SQLite importer take an exclusive lock on their schema.

To migrate an older installation, stop the SQLite server. Keep the source database and any associated WAL together. Run the following from `game` before any new accounts or matches exist in the target.

```sh
npm run import-sqlite -- matches.sqlite
npm start
```

The importer reads a consistent snapshot, checks each inserted row and commits in one transaction. It refuses to overwrite populated tables. Keep a backup of the source database. The server runs only the current engine. Older saves that stored button positions need an exact match for the board and menu preceding each move.

For a private backup of the launcher-managed cluster, use the following commands inside `game`. Keep a protected copy of the dump on a separate disk, outside `public`. It includes private hands, chat, hashed credentials and the state of recovery keys at backup time.

```sh
umask 077
./postgres run pg_dump -Fc --exclude-table-data=public.sessions \
  --exclude-table-data=public.email_verifications -f "netrunner-$(date +%Y%m%d-%H%M%S).dump"
```

Restore to an empty database with `pg_restore --single-transaction --no-owner --dbname="$DATABASE_URL" backup.dump` before launching. Players sign in again and request fresh verification links. Rotate `GOOGLE_COOKIE_SECRET` before serving a restored database to invalidate outstanding Google proofs. A restored password or recovery key may predate a change. Accounts and guest ownership also revert to the backup date.

### Hosting

The game only binds to loopback. `PORT` changes the HTTP port. For access from another computer, follow the [hosting and security guide](SECURITY.md). Configure a local HTTPS proxy and `PUBLIC_ORIGIN`. Public sign-up is closed by default. Direct HTTP on the LAN is disabled.

Passwords use salted [scrypt](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html#scrypt). Recovery keys and random 30-day session tokens are stored as hashes. Session cookies are HttpOnly, SameSite Strict and Secure on HTTPS. Sign-in and recovery attempt limits are shared across game processes in PostgreSQL. The host can access the database. Operators manage backups, monitoring, moderation and account recovery.

## Where to make changes

| Area | Start here |
| --- | --- |
| Match and turns | [Match](engine/match.ts) owns the seeded board, suspended decision, turn order and priority. [Actions](engine/actions.ts) builds the legal menus. |
| Card effects | [Card definitions](engine/cards/README.md) use the [Game API](engine/api.ts). [Reactions](engine/reactions.ts) matches simultaneous effects, rechecks sources and resolves them in player order. [Turn history](engine/turnHistory.ts) counts occurrences even when the observer is inactive. |
| Installs and costs | [Install planning](engine/installPlan.ts) quotes and validates selections. [Installation](engine/install.ts), [memory](engine/memory.ts) and [rez](engine/rez.ts) resolve them. [Payments](engine/payments.ts) allocates credits and groups reactions to one cost. |
| Runs | [Run phases](engine/run.ts) govern movement, success and run end. [Encounters](engine/encounter.ts) handle subroutines and nested encounters. [Access](engine/access.ts) handles breaches, steals and trash options. |
| Smart pauses | [Priority](engine/priority.ts) applies private preferences and public board stops. Card definitions advise Smart when to pause. [Breaker logic](engine/breakers.ts) ranks legal plays. |
| Hidden information | [Board projection](engine/projection.ts) controls card visibility. [Server projections](server/model.ts) control access to seats and match history. |
| AI and hints | [AI entry point](ai.ts) and [strategy guide](AI.md) |
| Server requests | [Server](server.ts) authorizes sockets and manages receipts and broadcasts. [Commands](server/commands.ts) assigns request budgets, checks seats and validates move plans. [Rooms](server/rooms.ts) and [solo setup](server/solo.ts) handle their respective game modes. |
| Recovery and accounts | [Match storage](server/matchStore.ts) owns transactions and live engines. [History](server/history.ts) reads seat-specific logs, rewinds and replays on the same connection. [Accounts](server/auth.ts) owns sessions and transactions. [Account helpers](server/accounts) validate inputs, verify credentials and serialize profiles. |
| Board feedback | [Per-player events](engine/transcript.ts), [event windows](logEvents.ts) and [visible board changes](ui/table/boardChanges.ts) |
| Recorded decisions | [Action identities](engine/choices.ts), [timing history](engine/replay.ts) and [save verification](server/recording.ts) |
| App and player state | [App](main.tsx) composes [navigation](ui/navigation.ts), [profile sync](ui/profile.ts) and the [socket client](ui/client.ts). [Frame](ui/Frame.tsx) owns shared navigation and dialogs. |
| Board interactions | [Match screen](ui/MatchScreen.tsx) owns one table and its [replay](ui/table/Review.tsx). See [controls](ui/table/useTableControls.ts) and [card routing](ui/table/board.ts) for board gestures. |
| Campaign | The [chapter registry](story/index.ts) maps saved chapter numbers to [story scripts](story/chapters). The [course](story/course.ts) defines seat changes, progress and how to resume. The [lesson registry](story/lessons.ts) supplies the guided openings. The [scene UI](ui/campaign) separates dialogue playback, briefings and the journal. |
| Decks | [Skirmish](ui/skirmish.tsx) and the [workshop](ui/decks.tsx) use the [format guide](ui/formatRules.tsx) and [deck rules](catalog.ts). [Draft handling](ui/deckDraft.ts) preserves conflicting edits. The [catalog](ui/deckCatalog.tsx) uses [ranked search](ui/workshop/search.ts) and shares [quantity controls](ui/workshop/cards.tsx) with the deck and card details. |
| Player controls | [Account UI](ui/account.tsx) manages session changes and guest transfer. [Forms and profile](ui/account) collect input and show recovery and sync status. |
| Styles | [Stylesheet order](ui/style.css) and component styles alongside the UI. Use [Select](ui/Select.tsx) for single-choice dropdowns. The [shared menu styles](ui/select.css) cover the field and the open list. Browsers without customizable pickers and players using forced colors keep the system menu. |
| Keyword help | [Definitions](ui/table/lessonTerms.ts) and [inline help](ui/table/keywordText.tsx) use the [tooltip control](ui/table/Readout.tsx) in the card inspector, guide, encounters and match instructions. Keep nested actions out of buttons. The subroutine selector pairs passive keywords with a separate info button. |
| Board references | [Visible copies](ui/table/boardReferences.ts) come from the current seat. Match the selected copy or current ice before highlighting multiple copies. [Locating a card](ui/table/useBoardReferences.ts) never selects or plays it. |
| Inline symbols | Use `richText` for action and card text with icons. Use `text` for native tooltips, accessible names and search. Store prices in the structured action fields and keep captions separate from choice IDs. |
| Credit symbol | [One gem shape](data/creditPath.json) is shared by the SVGs and the inline font for `₡`. After editing the shape, regenerate the bundled glyph with `python3 design/credit.py` using fontTools. |

Run `npm run check`, `npm test` and `npm run build` from this directory. [Tests](tests) are grouped by area. The Node test clients use the development dependency `ws` and start Bun servers in disposable PostgreSQL schemas. The production build checks ruling coverage from the in-process suites. Browser code should import shared timing labels from [timing.ts](engine/timing.ts) and consume seat views. The private engine and card programs belong on the server.

[Replay storage](REPLAY.md) explains how playback and recovery work. Replays show recorded outcomes alongside current card text and art. After an erratum, the wording can differ from the effect you see.

Replay schema 2 stores the chosen action and automatic timing decisions in `steps.key`. The compressed `steps.frame` holds the recorded views and a private list of action IDs for the pending menu. The server verifies the last board on restart. After an engine change it checks every board on the active branch, including hidden cards and deck order. Every pending button must still map to exactly one legal play. A compatible match adopts the current engine fingerprint when its next move or rewind commits. No database migration is needed.

When players are connected to different replicas, each replica keeps its last verified board in memory. It can apply just the intervening recorded moves when their parent revisions lead back to that board under the same rules and branch. It verifies the result and pending menu against the saved head before accepting a new move. Rewinds, rules changes and cache misses replay from the opening deal.

The production image records its workflow run number in `GAME_RELEASE_NUMBER`. Replicas running the same rules can take turns serving a match. When a match advances under new rules, older releases with a different fingerprint can still show its recorded board, but advancing or rewinding it requires a current replica. A player on a retiring replica can reconnect after the rollout. To restore earlier rules deliberately, publish them as a new release so the server verifies each recording before continuing.

## Rules and content

The [card interaction audit](CARD_AUDIT.md) links each tested effect or modifier to a named test that fails without it. The [per-card results](bench/card-audit.csv) also show which controls were exercised on desktop and touch. The audit includes commands and the limits of each check.

The independent TypeScript [engine](engine.ts) runs a coroutine for each active match. [Card programs](engine/api.ts) implement costs, queries, effects, modifiers and triggers. The [registry](registry.ts) maps canonical card IDs to modules. Suspensions yield ordered legal actions. An HMAC-based stream produces reproducible random choices and opaque handles. On recovery the server replays the active path of inputs and compares the board to its stored frame. Undo forks the input history. PostgreSQL transactions bind revisions, branches and duplicate command receipts to the seat. React renders cards and controls. CSS and the Web Animations API animate card movement, runs and scoring. Rules never wait for animation.

The [build manifest](public/manifest.json) identifies the release, deck IDs, card IDs and ruling references. The build checks registration, art, decklists and that each ruling has a passing named test or an explicit exclusion. Data and legality use the [bundled NSG snapshot](../library/nsg/README.md) of November 16, 2026 and Comprehensive Rules 26.03. There are 606 NSG designs and seven reprints of earlier designs. No legacy-only card pool is required. Uprising booster entries are counted once. Open NSG is an unbanned house format.

| Content | Count |
| --- | ---: |
| Canonical card definitions with modules | 613 |
| System Gateway / Elevation / Vantage Point | 77 / 82 / 66 |
| Other NSG expansions | 388 |
| Local NetrunnerDB ruling records shown in the inspector | 864 |
| Distinct ruling records referenced by passing tests | 859 |
| Records concerning etiquette, art or flavor text | 5 |
| Prebuilt legal lists | 23 |
| Story chapters / choice paths / epilogue variants | 10 / 32 / 16 |

**This is a playable beta.** Having a module for every card does not establish conformance with every interaction. Four identities have no in-game ability and use deck or game setup rules. Remaining risks include simultaneous triggers and replacement effects, nesting and changes of position during runs, trigger ownership, attachment movement, and deductions from skipped priority windows. Fast play is intentionally selective. The bots plan around their own lists. Architect also uses an offline model, trained on simulated games, to estimate whether a remote contains an agenda. [AI results](AI.md) compare strategies, difficulties and unfamiliar decks. Unfamiliar combinations can produce poor recommendations. See [campaign and card notes](story/RULES.md) and [acceptance results](CHECKS.md).

Card text, illustrations, frames and proper names remain the property of their respective owners. See the [asset provenance](../library/art/README.md). The local card library does not grant redistribution rights. Campaign illustrations were generated for this project. Barlow font licenses are in `public`. Dependency notices are in the [toolchain](../toolchain/NOTICES.md).

## Public Kubernetes deployment

The production game is served directly at [traceseven.net](https://traceseven.net/) and [netrunner.penguintoast.net](https://netrunner.penguintoast.net/). Both connect to the same game and PostgreSQL database in DigitalOcean. The branded aliases `trace7.net`, `www.trace7.net` and `www.traceseven.net` redirect to the primary address, `traceseven.net`, preserving the path and query string. The home infrastructure Terraform project defines the cluster, network, storage, release controller and workloads. The public connector reaches the game through its in-cluster proxy.

The [production workflow](../.github/workflows/production.yml) runs when game inputs change on `main`. You can also dispatch it on `main` to rebuild. On the home mini PC, the repository-specific `netrunner-build-k3s` runner builds and tests the image and publishes it to GHCR. The protected deployment job runs on `netrunner-k3s`. It [mirrors the complete image](deploy/mirror_release.py) into the private DigitalOcean registry and checks the destination manifest against the tested digest before requesting a Kubernetes rollout. Its log reports the time spent preparing Skopeo, copying the image, and verifying the digest. DOKS has its own read-only registry credential.

Configure the `trace7-production` GitHub Environment for the protected main branch. Set `TRACE7_IMAGE_REPOSITORY` to `registry.digitalocean.com/trace-seven-production/netrunner` and store the registry writer's Docker config JSON in `TRACE7_REGISTRY_DOCKER_CONFIG`. The deploy job reads GHCR with its job token. It receives `TRACE7_API_SERVER` and `TRACE7_CA_PEM` as variables. The protected `TRACE7_ISSUER_TOKEN` secret holds the dedicated Kubernetes issuer credential. Its only write permission is requesting a short-lived token for the release service account. An operator can revoke it by removing its Kubernetes token Secret or RoleBinding.

For initial provisioning, dispatch the workflow on `main` with `mirror_only` enabled. It builds and tests a release, seeds its digest into the registry and skips Kubernetes promotion. Use that digest in the initial workload. Set the repository variable `TRACE7_DEPLOY_ENABLED=true` to mirror and deploy subsequent pushes. Each mirror has a `sha256-<hex>` tag. When reclaiming registry space, preserve the running, rollback, and Terraform bootstrap images along with any pending release. Verify that older images can be recovered from GHCR before pruning their mirrors. A failed mirror leaves the current release serving. The copy and verification steps log recognized registry error categories and HTTP statuses when available.

DigitalOcean can make the registry read-only during garbage collection. If a destination write explicitly reports that condition or registry maintenance, the mirror waits 30 seconds before retrying the same digest. All copy attempts share a five-minute deadline. A generic access denial or quota error stops the copy. If cleanup lasts longer, rerun the failed deployment job after the registry accepts writes again. Kubernetes promotion requires a successful destination digest check. [DigitalOcean registry cleanup](https://docs.digitalocean.com/products/container-registry/how-to/clean-up-container-registry/)

The [release client](deploy/push_release.py) exchanges the issuer credential for a ten-minute namespace token. It updates the single `trace7-release-intent` ConfigMap with the digest and workflow run number using the current resource version. A retried run can confirm the same digest, and a newer run takes precedence. The release controller applies that digest to the game and its schema init container. CI reports readiness once the controller has applied the requested run and Kubernetes reports one updated, Ready and available replica.

### Production monitoring

The home mini runs Prometheus and hosts the **Trace Seven** folder in Grafana. Tailnet operators can open either dashboard directly.

| Dashboard | Definition | Coverage |
| --- | --- | --- |
| [Service health](https://grafana.home.penguintoast.net/d/trace7-overview) | [overview.json](monitoring/dashboards/overview.json) | Public and guest probes, rollout, HTTP, WebSocket commands and queues, PostgreSQL and backups |
| [Gameplay and AI](https://grafana.home.penguintoast.net/d/trace7-game) | [game.json](monitoring/dashboards/game.json) | Activity, match outcomes, faction matchups, AI wins by side and difficulty, decision time, Adaptive tiers and errors |

Edit these JSON files to change a panel or its Prometheus query. Preserve each dashboard's `uid` so bookmarks keep working. The raw and long-term Prometheus datasource UIDs are `trace7-prometheus` and `trace7-prometheus-longterm`.

From the repository root, run `python3 -B game/monitoring/publish_dashboards.py check` before committing. Pull requests validate the definitions. When changes reach `main`, the home runner publishes both dashboards and waits for Grafana to return the matching definitions from the **Trace Seven** folder. To restore an earlier dashboard, revert its JSON change in Git. [Dashboard workflow](../.github/workflows/dashboards.yml)

The public HTTPS probe checks whether the game accepts traffic. The guest probe obtains a temporary guest cookie, connects over WebSocket, and reads the serving release. It closes the connection after the hello reply, without creating an account or starting a match.

Set `OTEL_EXPORTER_OTLP_METRICS_ENDPOINT` to the collector's full `/v1/metrics` URL to enable game instrumentation. The game sends cumulative metrics over OTLP/HTTP to a collector inside the DigitalOcean cluster. In Kubernetes, set `POD_UID` from `metadata.uid` to distinguish overlapping replicas and `OTEL_RESOURCE_ATTRIBUTES=deployment.environment.name=production` to identify the environment. The existing `GAME_RELEASE_NUMBER` identifies the revision. Local games run with telemetry disabled when the endpoint is unset.

The game records HTTP duration by route group, method and status class, plus open WebSockets, command queue wait and command duration by operation category and outcome. Use the queue histogram to distinguish a slow command from time spent waiting behind earlier work. The socket gauge counts connections, so a player with two tabs can appear twice. Metrics use fixed categories and omit player identifiers, request URLs, OAuth parameters and command contents.

Game counters record activity after the database commits. Balance panels count only the first result and separate concessions from played outcomes. Timings for AI decisions exclude scripted choices and animation delays. See the [monitoring guide](monitoring/README.md) for panel definitions, sampling limits and rollout checks.

Home Prometheus initiates the scrape through the firewalled DOKS API using a dedicated read-only identity for the collector's metrics Service. The home infrastructure project manages the collector, scrape jobs, Grafana, its private route and its datasources.

### Registry retention

After a normal production deployment reports `ready`, the [production workflow](../.github/workflows/production.yml) runs the infrastructure project's retention script on the home runner. It protects the serving release, its verified rollback, the Terraform bootstrap image, pending releases, and the platform and attestation manifests they reference. It checks that superseded releases can be recovered from GHCR before removing their mirrors. DigitalOcean's automated garbage collection then reclaims unreferenced layers. A retention failure marks the workflow unsuccessful after the new game has already deployed. The deployment step's `Trace Seven release: ready` receipt confirms which operation succeeded.

To run cleanup independently, dispatch [Trace Seven registry maintenance](../.github/workflows/registry-maintenance.yml) on `main`. It uses the same production concurrency group and runs without rebuilding or deploying the game. Both entry points use the branch-protected `trace7-registry-retention` environment. Configure `TRACE7_BOOTSTRAP_DIGEST`, `TRACE7_API_SERVER` and `TRACE7_CA_PEM` there, along with the read-only Kubernetes observer secret `TRACE7_RETENTION_OBSERVER_TOKEN` and the DigitalOcean registry maintenance secret `TRACE7_REGISTRY_RETENTION_TOKEN`. The latter can delete registry data. The job's GitHub token reads Actions, repository contents and packages to verify release history and source images.

### Building and running the production image

Each build job gets a fresh checkout and Docker daemon. Its named Buildx builder, `trace7-ssd`, reuses BuildKit state on the mini PC’s SSD across jobs. The home infrastructure project configures cache garbage collection and pins the BuildKit image. Successful builds also export to the GitHub Actions cache so an empty SSD cache can recover layers. The lockfile keys the dependency layer. Card art, voice clips and production dependencies have separate image layers.

The build runs the rules suites on Node and Bun and generates the browser bundle on Node. Runtime-only files such as the privacy notice go directly into the release image. The integration target adds server tests to that same release and exercises them against a disposable database. A public-mode startup check uses the initialized schema and a separate runtime login. Successful builds publish `ghcr.io/penguintoast/netrunner:sha-<full-commit>`.

Build the production image from the **repository root** with `docker buildx build --load -f game/deploy/Dockerfile --target runtime -t netrunner:local .`. The image starts Bun 1.4.4 with its native WebSocket implementation in `/srv/netrunner/game` as UID 1000. It listens on loopback port 4310 and expects a same-pod reverse proxy for HTTPS and WebSocket traffic. Production sets `PUBLIC_ORIGIN=https://traceseven.net`, `PUBLIC_ORIGIN_ALIASES=https://netrunner.penguintoast.net` and `PUBLIC_REGISTRATION=1`.

The same digest also gets a GHCR `main-<workflow-run-number>-<commit>` tag. Retrying an older run keeps its original number.

The Deployment normally runs one game pod. During a rolling update Kubernetes starts one extra pod and waits for it to serve before retiring the incumbent. With `GAME_MULTI_ACTIVE=1`, each pod handles HTTP and WebSocket connections from its own loopback proxy and runs game logic itself. Game pods can run on different nodes with access to the same PostgreSQL Service. They need no game volume, direct network connection to each other or sticky sessions. PostgreSQL runs in a separate StatefulSet with its own persistent volume.

Transactions lock the affected match or room. A committed move and its request receipt stay together, so a reconnect to another pod can safely resend a move. PostgreSQL notifies the other pods after commit. Each sends updated views only to the appropriate seats. When a pod retires, it drains accepted work and asks browsers to reconnect with their original request IDs. Each serving replica holds a shared maintenance lock, so imports and incompatible migrations require stopping all replicas first.

The init container runs `bun --no-env-file --no-install server/initDatabase.ts` with the schema owner's `DATABASE_URL` and the existing login name in `GAME_RUNTIME_ROLE`. The game uses the runtime login's own `DATABASE_URL`. A current schema can be checked while the incumbent serves. The first migration from an unversioned installation needs a maintenance cutover with the old writer stopped. Schema changes that break compatibility also require a planned migration.

Use the default command for the game container. The production image contains no Node executable or npm `ws` package. Before upgrading from the dual-runtime image, change the **schema init container** on that existing image and confirm it starts successfully.

```yaml
command: ["bun"]
args: ["--no-env-file", "--no-install", "server/initDatabase.ts"]
```

Keep the working directory and database credentials unchanged. To roll back a deployment, select a previous release compatible with the init command, database schema and saved matches. See the [runtime checks](CHECKS.md#bun-only-server) and [WebSocket limits](SECURITY.md#server-runtime).
