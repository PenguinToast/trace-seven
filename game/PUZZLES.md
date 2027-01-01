# Puzzles

Choose **Puzzles** on the home screen. **Official** includes Daily Three and 54 challenges. **Community** lists public puzzles by players. Sign in to **My puzzles** to create and manage your own. Architect plays the other side.

## Build and share a puzzle

1. Select **New puzzle** (+ on a phone). Start with an empty Runner or Corp board, or try **First breach** or **Final advance**. Edits and recorded moves save to your account as a private draft.
2. Select a card, pile, empty ice slot or player stat on the table. Use **Add cards** for any other zone, or **Flip board** to bring the opposite hand into view. Search by card name, type, faction or rules text. On smaller screens, **Cards in zone** opens the numbered list of copies.
3. Use **New server** in the server row. Pick **Root** or **Ice** and add a card or move an existing copy. Cancel before placing the first card to leave the board unchanged. You can set counters, rez state and order on individual copies. Decks start at the top and ice starts nearest the root.
4. Open **Goal & setup** to set the solver, goal, resources, title, cover and difficulty. **Starting turn** selects which side acts first. Set that side’s remaining clicks and the number of **Solver turns**. An opponent’s opening turn doesn’t count toward the limit. **Intel & Hints** lets you disclose starting facts, add up to two hints or write an explanation for players who solve the puzzle. All three are optional. Check the solver’s view with the eye button. The editor can see both sides.
5. **Record solution** opens the puzzle on the same table. If the opponent starts, a new recording pauses for you to choose their replies. Select **Let Architect finish** to leave those decisions to Architect. Play the solver’s side until you win. Step back to try a different move, or select a move in **Review moves** and choose **View board** to play from just before it. **Match log** shows events from the start of that line through the selected position, including after you resume a recording. A different move replaces the remaining line. You can restore the previous line during that editing session. Editing the start rechecks the recording and shows where you need to replay it.
6. Once every line is verified and at least one wins, choose **Publish puzzle**. Keep **Private link** selected and confirm to get a link, or choose **Public** to list the puzzle in Community.

To start a card facedown in **Archives**, select that copy in the discard pile and uncheck **Faceup**. The Runner sees a card back until the card is revealed. In JSON, use `{ "id": "hedge_fund", "faceup": false }` in `corp.discard`. A bare ID such as `"hedge_fund"` starts faceup.

In **Goal & setup → Turn history**, select **Add** in a section to search by action, card or location. Tap the information icon for help or to see an ability’s cost and other effects. Set remaining clicks and cards on the board separately.

- Under **Earlier actions**, choose a basic action or an ability on a particular copy and set how many times it was used. Two copies of the same card count as different actions, as do two different abilities on one copy. You can choose an ability even if you can no longer pay for it. Moving a copy in the editor keeps its counts. Deleting it from the puzzle clears them.
- If an ability removed its source from the game, use **Add cards** to place the copy in its owner’s **Removed from game** pile. Then choose its ability in **Earlier actions**. You can also move an existing copy there and keep its action counts. Both piles are available in Intel and opponent reply conditions.
- If you leave the source out of the puzzle, use **Ability · Resource** for a Runner resource or **Other action**. Each group counts as one distinct action. Include the copies when repetition matters.
- **This turn** includes events caused by other cards. For example, if the Runner played a run event and succeeded on HQ, count one **Play · Event** action. Under **This turn**, add **Play · Run event** and **Successful run · HQ**. That success also counts as a run on HQ. **Any server** is a total, including the runs on named servers.
- **Installed this turn** and **Used this turn** let you identify a specific copy and mark a listed ability as used. For limits shared by several cards, choose the relevant event under **This turn**.
- **Last turn** records steals, trashed Corp cards and successful runs. **Mark** sets which central server is marked.

Under **Starting timing**, select **Corp** or **Runner** to set that side’s pauses and payments for the puzzle. To script a particular payment, set **Choose credit sources** to **Always** for the side that pays.

While recording, use **Pause next** for a single stop. Open **Timing** beside it to change **Smart** to **If able**, **Always** or **Pass** for individual windows, or turn on **Stop at all windows**. Change the setting before the action that opens the window. If you missed it, step back first. Under **Choose credit sources**, **Smart** asks when the source matters. **Always** and **Stop at all windows** ask whenever there’s more than one way to pay. Changes during recording appear in the solution and rewind with your moves. Solvers start with the puzzle’s settings and can change their own pauses and payments without affecting other games.

### Record the opponent

When the solver starts, Architect plays the other side by default. To choose the next replies yourself, select **Architect** in the top bar and then **Record opponent replies**. The editor pauses when the other seat has a choice. Tap a legal reply. When there are more than six legal moves, open **More actions** to see them all. The longest lists also let you search. Select **View board** (the eye on a phone) to play from that seat. Confirm with **Record reply**. **Let Architect choose** skips one prompt. **Let Architect finish** stops prompting. Replies you already recorded still apply.

To record a payment, select **Choose credit sources** at the opponent’s payment prompt. Assign credits to the sources you want, select **Pay**, then confirm with **Record reply**. Check the split before confirming. When two copies of a card can pay, the editor records each copy’s position and amount, including zero.

To change the opponent’s pauses during a line, open **Timing** from their board before the action that needs the pause and record the setting as a reply.

You can also finish a line first. Open **Review moves** and select an opponent move, including one made by Architect. Select **Branch here**, choose the reply and confirm. To change the original recording, choose **Edit reply** and then **Update this line**. You can branch again after several shared replies. Switch lines in **Review moves** to check them or remove one.

For example, run a remote with unrezzed ice. Record the Corp rezzing it and complete the win. Branch at that approach, pick **Leave unrezzed**, and add two conditions under **All conditions**. Choose **Rig**, select Cleaver and leave **Present** selected. Choose **Player stat**, **Runner**, **Credits**, **≥** (at least) and 6. The editor shows whether each test matches this board. If your opening misses, replay from the start with enough credits. The original, unconditional rez remains available otherwise. **On later approaches too** checks the rule again on another approach to the same ice in the same turn. In Corp puzzles you can record the Runner’s actions and card choices in the same way.

Conditions can use hidden cards. Give solvers the clues they need in **Intel & Hints**. Only the opponent follows the script. The solver can win with any opening. When no legal reply applies, Architect decides.

Use **View board** to record a selection of several cards, discards, install replacements, subroutines to break or an ability order as one reply. A queued order can resume after a question or be canceled, just as in a match. Imported action plans only offer replies between turns.

On the Runner opponent’s board, drag a card onto the server you want to run or onto the ice or installed card that will host it. For a breaker powered by the grip, choose the subroutines to break and the cards to trash, or trash one card for strength alone. Confirm the whole selection with **Record reply**. If another payment or reaction interrupts the shortcut, answer it separately. The Runner stops there and leaves any remaining grip cards unspent. Choose again if you still want to finish the play.

### Respond to a mistake

Branch from a solver move, try the mistake and record the opponent’s reply. If the attempt ends at **Goal missed**, select **Keep opponent replies**. To stop earlier, open **Review moves** and check **Opponent replies only** for that line. You can uncheck it to finish recording a win. If you started with the mistake, **Record solution** starts a new line and keeps the replies you verified.

The game matches replies to decisions and board conditions. For example, if the Corp should rez a piece of ice only when the Runner approaches with no credits, add a **Runner · Credits · = · 0** condition to the rez. The Runner can reach that position by any route. Matching conditional replies take priority over unconditional ones. If they still tie, a winning line takes priority over a line marked **Opponent replies only**. Remaining ties rotate on restart.

**Replies verified** means the line played legally and reached every recorded reply. It must have at least one move you chose for the opponent. If another line overrides it, check **Other replies here** and add conditions that distinguish the two positions. **Watch solution** skips these lines and shows a win, even after the solver encounters a reply from one of them.

### Review and compare solutions

**Solution** and **Review moves** open the move log. Numbered rows are the solver’s moves. A lock marks a recorded reply and a hollow diamond marks a choice made by Architect. Select a row to see the relevant card, conditions and both credit totals before that decision. Browsing the log leaves the recording alone.

Select **Starting position** or the solver move you want to replace, then **Branch here**. The new recording starts immediately before that move. It keeps earlier moves and replies, and pauses for new opponent choices. Two different winning recordings can use the same replies or leave everything to Architect. Exact copies cannot publish. If a new unconditional reply competes with an earlier Architect choice, the editor can explicitly delegate that choice on the older line. Matching conditions still take priority. Recheck both wins when changing a condition.

With two or more recordings, **Compare lines** shows the shared opening once, then puts the two continuations side by side. A dash means that line has no corresponding move. Pick a move in either column to inspect or branch there. With three or more lines, use **Change lines** to pick another pair. Imported legacy plans with between-turn replies can be compared and branched at their recorded replies. They still require distinct opponent plans.

### Copy and share a puzzle

Open **Solution** or **Review moves** and choose **Download JSON** at any point, even in an unfinished draft. The file includes hidden cards, all branch conditions and solutions. Use a puzzle link to share without revealing them. In **My puzzles → New puzzle → Import JSON**, select one puzzle file. It opens as a new private draft with the same deal seed. The original draft, publication and share key stay untouched.

| State | Who can open it |
| --- | --- |
| Draft | Only you, in My puzzles. You can save an unfinished position or partial solution. |
| Private link | Anyone with the full link, including a guest. The puzzle stays out of Community. Treat the link as a secret. |
| Public | Anyone from Community or the puzzle’s link, including guests. |

Both kinds of shared puzzles show your player name. The title, notes and hints stay in the language you wrote them in. Starting facts, goals and card names use the player’s game language. Recording a solution in the builder never awards a solve. Players can use any winning line.

**My puzzles** shows which edition is live and whether there are unpublished changes. **Share puzzle** lets you copy the current link, update the publication or unpublish. Editing alone leaves the live puzzle untouched. Publishing edits replaces it with a new link. Unpublishing returns it to a draft and stops new players from starting. Players who already started keep their version, solution and progress under the usual retention rules. Switching a public puzzle to a private link requires a new key for new players.

Community shows the newest 54 puzzles first. Use **Load more** to include older entries in the filters and search.

Each account can keep 100 puzzles. The editor supports up to 8 lines with 300 solver moves and 24 opponent replies each, 5 solver turns, 200 cards including identities, and 50 installed cards. Large positions or long lines can reach the 64 KB request, 400-step simulation or 16 MiB replay limit first. An import can contain up to 1 MiB of formatted JSON and must fit the request limit once compacted. Verification checks each submitted line. Other solutions may exist.

### Start with hosted cards

Select a piece of ice in the starting position, choose **Host a trojan** and pick the program. Use **Add counter** to set its starting counters. You can also add a trojan from **Rig** and choose the ice. Reordering the ice keeps the program on the same copy.

On other eligible cards, choose **Host a card**. The picker follows the host’s rules. For example, a program installed on Muse uses memory and can host cards of its own. A program stored on Madani uses no memory until the Runner installs it. Move or remove the hosted cards before removing the host.

In JSON, put the program in the `hosted` array of that specific ice. It belongs to the Runner and counts toward installed cards and memory. Leave it out of `rig` to avoid adding another copy. This example of a `servers` entry puts Botulus with two virus counters on the outer of two copies of Palisade.

```json
{
  "id": "hq",
  "ice": [
    "palisade",
    { "id": "palisade", "hosted": [{ "id": "botulus", "counters": { "virus": 2 } }] }
  ]
}
```

The same format works on a card in `rig`. Each child belongs to its printed side. The host determines whether its children are installed, what they can be and how many it can hold. Only installed cards can have counters or host other cards. Cards on Read-Write Share start facedown. On Matryoshka, use `{ "id": "matryoshka", "faceup": false }` for a facedown copy or `"matryoshka"` for a faceup copy.

In **Intel & Hints**, select the hosted cards under **Zone**. The editor initially shows only their count. Choose **Card name & counter** to reveal one copy and its balance. **Reveal host name** is optional for each host. Check the preview, especially if the ice is unrezzed.

When editing a reply, choose a hosted card’s location from **Zone** or choose a board zone and **Add host**. You can pick a host by name, slot or both. Add another host for a card nested one level deeper. Use **Specific slots** for the cards on the last host.

For the position above, this intel entry names the second Palisade and shows how many virus counters its first hosted card starts with.

```json
{ "zone": "ice", "server": "hq", "hosts": [{ "position": 2, "id": "palisade" }], "start": 1, "counter": "virus" }
```

This reply condition checks that Botulus is in that slot and has at least two virus counters at the decision.

```json
{ "zone": "ice", "server": "hq", "hosts": [{ "position": 2, "id": "palisade" }], "start": 1, "count": 1, "card": "botulus", "counter": "virus", "atLeast": 2 }
```

Both address the same copy as a recorded puzzle move with `uid: "hq.ice.2.hosted.1"`. Positions follow the same nested `hosted` arrays as replays and restored boards. Each position starts at 1 within its parent. A slot identifies whoever occupies it at the time of the check. Leave the position out of a reply condition to follow a named host anywhere in that zone. A puzzle selector never needs a match-specific UID.

For help editing a position with an LLM, give it an exported draft, this guide, the [puzzle types](puzzles/types.ts) and the [card IDs](data/cards.json). Ask for one edited puzzle object. Import it as a new draft and check the board and each winning line before publishing. The file reveals the hidden cards and solution to anyone you share it with.

The [editor](puzzles/hosting.ts) gets candidate cards, storage orientation and limits from the [Rust placement rules](rust/rules/src/puzzle/position/attachments.rs). It can offer a program for NetChip while you are still building the rig. The referee checks the complete position, including the number of NetChips, without firing play, install or rez effects. A held card counts toward the owner's deck and inventory. Only installed children count toward the installation limit.

After changing a host or a card that attaches itself, run `cargo test --locked -p trace7-rules export_editor_hosting -- --ignored` in `game/rust` and commit [the generated public filters](data/puzzleHosting.json). The ordinary Rust test recomputes them and rejects stale data. The [editor checks](tests/puzzles/hosting.test.ts) exercise selection, inventory and reopening for the supported setup hosts.

The reply editor sends a proposed condition to the [private author replay](rust/server/src/native/matches/puzzles/solution/author.rs) at the exact opponent decision. The [same evaluator](rust/server/src/native/matches/puzzles/condition.rs) selects the reply during play. It returns the value and match result of each clause only to the author. A missing host has no value. An eligible host with no installed children has zero counters, even with an event attached as a condition. Changing the condition or the replay invalidates the preview.

## How the editor uses the table

The [editor](ui/puzzleBuilder/Editor.tsx) renders the same [Table](ui/table/Table.tsx) as a match. Optional position controls in [useTableControls](ui/table/useTableControls.ts) route card, pile, stat and server selections to the editor. Preview and recording remove those edit bindings. The board owns layout, card rendering, install targets and move controls. Add new board features there. Extend the editor’s bindings only if a feature needs an authoring action.

[Zone helpers](puzzles/editorZones.ts) map the scenario to editable slots. The [recorder](ui/puzzleBuilder/useRecorder.ts) saves portable decisions, and the [simulation](rust/server/src/native/matches/puzzles/solution/author.rs) rebuilds the position from the immutable seed and the selected prefix. It uses the game’s move parser and puzzle replay rules. The [publication service](rust/server/src/native/puzzles/drafts.rs) checks the saved revision and winning line on the server. [Migration 14](SECURITY.md#player-puzzles) adds account drafts and snapshots for attempts without changing the official catalog.

## Choosing an official challenge

- **Daily three** changes at midnight UTC. Start with an Introductory puzzle, switch sides for an Intermediate one, then take on an Advanced or Expert finish. Play them in any order. **Next daily puzzle** takes you to one you still need today.
- A daily pick uses the same board as its library entry. Solving it from either place counts that day. If you finished it on a previous day, **Restart** to try again for today's check mark. Your library credit stays. When the date changes, you can finish any open board at your own pace.
- Search by puzzle title, goal or a card in the position. Combine side, difficulty, goal and progress to narrow the list. **Surprise me** picks from that list, giving unsolved puzzles priority. **Clear filters** restores the whole library.
- Return to the library to pick up where you left off, even after rotating the screen. If solving a puzzle removes it from the list, the next puzzle takes its place. At the end of the list, you’ll return to the last match or **Clear filters** if none remain.
- For **Trash cards**, look for a named target or a number to remove. Only opposing cards that you trash while they are installed count. Trashing a copy from R&D, paying a cost with your own card or losing a card to the game rules won't help.

| Difficulty | Runner | Corp | Total |
| --- | ---: | ---: | ---: |
| Introductory | 6 | 5 | 11 |
| Intermediate | 7 | 8 | 15 |
| Advanced | 6 | 8 | 14 |
| Expert | 8 | 6 | 14 |

## Multi-turn challenges

Look for **2 turns** or **3 turns** on the puzzle cards and daily picks. For a first try, start with **Incubation** as Runner or **Double Exposure** as Corp.

| Side | Puzzle | Your turns | Challenge |
| --- | --- | ---: | --- |
| Runner | Incubation | 2 | Get through Kessleroid and still afford Bellona. |
| Corp | Double Exposure | 2 | Score an agenda in each of two servers. |
| Corp | After Hours | 2 | Score twice with only one click left this turn and the second agenda in Archives. |
| Corp | Match Point | 2 | Protect the winning agenda against either of two breakers. |
| Runner | Branch Office | 2 | Prepare to steal through either of two Corp lockdowns. |
| Runner | Demolition Contract | 3 | Trash four assets before one of them wins the game for the Corp. |
| Corp | Eviction Notice | 3 | Time a flatline against a Runner starting with a full grip. |
| Runner | Musical Chairs | 2 | Reach an agenda behind three pieces of ice with no credits. |

In **Match Point** and **Branch Office**, Architect chooses a reply after your first turn. The starting intel shows the cards it might use. Watch what it plays before committing to your response. Winning against either plan earns a solve. **Restart** can change the reply when both plans fit equally well. **Step back** or **Rewind** before the choice and a different opening can draw a different reply. Reconnecting preserves the choice. **Watch solution** shows a winning opening and how to beat the plan you faced.

## Playing a position

The board opens during your action phase unless the puzzle says **Opponent starts**. In that case, you can respond during the opponent’s opening turn. Some puzzles give you extra knowledge under **Starting position**, such as the top card of R&D or what happened last turn. On a small screen, open **Intel & Hints** to read it. On puzzles without hints, look for **Solution** or **Intel & Solution**. Hover over an underlined card name for its full image or select it for the rules.

Meet the goal by the end of your final turn. Only your own turns count, including a partial turn if you start. Between your turns, Architect gets a full turn and can win. The next turn starts normally, including new clicks, start-of-turn abilities and the Corp’s mandatory draw. The board keeps a running total when you need several scores, steals or trashes.

There is no clock. Use the same board controls, breaker shortcuts, paid abilities and timing settings as in a regular match. You can still score or use an eligible paid ability after spending your last click. For a partial break, select the numbered subroutines and choose a source at the quoted price. To activate a breaker manually, inspect it with ⓘ or Shift-click.

- **Step back** takes back your last decision and any opponent response. If only the opponent has acted, **Restart** lets you replay the opening. **Rewind** lets you choose an earlier decision while the puzzle is in play.
- **Hints** reveals each available clue in turn. Closing the dialog keeps your place while you play. After you solve the puzzle, **Solution** shows the author’s explanation if they wrote one.
- **Watch solution** plays a winning line from the opening position on a separate board. Pause, change speed, step forward or back, scrub, or open the move list. **Back to puzzle** returns to your own attempt. Help is free. Watching a solution never awards a solve.
- **Restart** restores the starting board, including the card order and credits. You can restart or step back even after solving or missing the goal.
- **Review moves** replays the line you actually played. **Next puzzle** opens another unsolved position matching your library filters. Return to **All puzzles** to change the selection.

Your individual progress is private. Reopen an entry in Puzzles to resume your latest attempt. Once solved, it stays marked solved even if you rewind or try again. During play and for **30 minutes** after the attempt ends, restarting replaces the line available for review. After that, **Step back** closes and **Restart** deals a new attempt. A new attempt needs an open game slot and, for a link-only puzzle, a current invitation. After 7 days without a move, an unfinished attempt appears in **Match history → Expired**. Open the puzzle in Puzzles to start again. Guest summaries and guest solve credit expire 30 days after the last move in that game. Campaign progress stays separate.

## Stats and comments

Select the solver and comment counts on an official or public Community puzzle to see its stats. You can also open **Stats & comments** while playing or after a solve. Tap, hover over or focus a stat for its definition. Comments may reveal the solution. Open **Comments** to read them.

- **Players** counts each guest profile or account once after its first recorded decision. This includes changing a setting if the change appears in the move history. Opening the puzzle or watching a solution doesn’t count.
- **Solvers** counts each player once, even across retries or multiple winning lines. Earlier solves count if the game result was still available when stats were introduced.
- **Rewinds** counts each successful **Step back** or **Rewind** once, however far back it goes. **Restarts** counts uses of **Restart**. Both totals include retries after a solve. Earlier games didn’t record these actions separately, so only new actions contribute.

Public totals survive game expiry. Playing again with the same guest profile or creating an account from that profile still counts you once per edition. A new guest profile counts separately. The totals don’t list players by name.

Sign in to post a comment of up to 500 characters under your current player name. You can delete your own comments. A puzzle’s author and game administrators can remove comments from its discussion.

Each published edition has its own stats and discussion. Drafts and private links have neither on display. Switching the same edition to a private link hides its discussion until it’s public again. Publishing edits, unpublishing or deleting the puzzle removes the old edition’s comments. Players who already started can still finish their copy.

## Expert positions

Choose **Expert** in the difficulty filter. Any line that reaches the goal counts.

| Side | Position | Challenge |
| --- | --- | --- |
| Runner | Wet Paint | Start with two clicks and steal three agendas from three protected servers. |
| Runner | Service Entrance | Steal from each central against a blockade on HQ and an access limit on R&D. |
| Runner | Scar Tissue | Survive core damage and pay for four steals on a single run. |
| Runner | Leapfrog | Get past three pieces of ice and reach the fourth card in R&D. |
| Runner | Some Assembly Required | Take two agendas from R&D and another from Server 1. |
| Runner | The Fourth Key | Steal an agenda from each of four servers. |
| Runner | Controlled Burn | Trash five installed Corp cards with two clicks. |
| Runner | Musical Chairs | Rearrange the defenses around Server 1 over two turns. |
| Corp | Closing Bell | Start with one card in HQ and put seven points in the score area. |
| Corp | Geometric Series | Start with one credit and flatline a Runner with seven cards in grip. |
| Corp | Perfect Pitch | Flatline Zahya through a five-card grip. |
| Corp | Grand Opening | Turn one credit and an empty score area into seven points. |
| Corp | Open Pit | Start broke and trash all four cards in the Runner's rig. |
| Corp | Critical Mass | Turn core damage and a stolen agenda into seven points. |

## Checking community puzzles before an upgrade

Use a stationary, isolated restore of schema 29 or 30 on a trusted machine. First run the [save and archive checks](rust/README.md#existing-live-games) with the matching Rust release and restricted login. Require both to pass and verify the archive counts. The SQL inventory reads the original puzzle definitions from the authenticated archive metadata. It cannot verify signatures itself. Repeat verification if the source changes.

From `game/`, point a read-only PostgreSQL client at that same restore. Stream the [inventory](maintenance/community-puzzles.sql) directly to the candidate server. It checks drafts, published editions (including link-only puzzles) and community attempts retained in either store, including withdrawn editions.

```sh
set -o pipefail
psql -XqAt -v ON_ERROR_STOP=1 -v VERBOSITY=terse < maintenance/community-puzzles.sql |
  rust/target/release/trace7-server puzzle check-community
```

The stream contains private positions, author text and solutions. Keep it out of logs and source control. The command reports counts by source and identifies failures by input row only. Separate attempts count separately. If one attempt has both a live save and an archived snapshot, matching definitions count once. Conflicting copies fail the check. Official puzzles and pruned histories without a retained snapshot are excluded.

Community publications can omit hints required by the official catalog. The command uses the publication rules, verifies each recorded solution and defense against its catalog pin, and checks that a fresh attempt can open. A playable draft prefix without a win is reported separately. A malformed input, stale answer or invalid publication fails the check. No puzzles are saved, migrated or republished.

## Exporting and adding puzzles

Start the local game once to initialize PostgreSQL. From `game/`, export a puzzle by ID to use as a starting point.

```sh
npm run --silent puzzles:export -- pocket-change > /tmp/new-puzzle.json
```

The npm commands invoke the native Rust server in command-line mode. You can also use a built binary from `game/` with no JavaScript runtime.

```sh
rust/target/debug/trace7-server puzzle check /tmp/new-puzzle.json
./postgres run rust/target/debug/trace7-server puzzle export pocket-change
./postgres run rust/target/debug/trace7-server puzzle import /tmp/new-puzzle.json
```

Each file contains one [puzzle object](puzzles/types.ts), including the full starting position, any opponent plans and their winning moves. Player attempts, decisions and solve dates stay private.

For a new solution, use both version fields from a [new editor position](puzzles/starters.ts). An export of an older official puzzle can omit either field.

| Field | Controls | For a new JSON solution |
| --- | --- | --- |
| `solutionPool` | Available designs and public choices for every recorded line | Use [`currentCardPool`](engine/poolVersion.ts) |
| `solutionVersion` | Recording format for timing, payment and priority prompts | Let the [Rust author](rust/server/src/native/puzzles/drafts.rs) stamp the current edition when recording starts |

Keep the original values when editing a recording. Even one opponent reply on an alternative line counts. An omitted pool on a recording selects the original pool. An unrecorded draft with no pin adopts the current pool when opened. A client that omits the field on a later save preserves the existing pin. The [validator](rust/server/src/native/puzzles/setup.rs) accepts explicit pool numbers from 4 through the current pool. Leave an original unversioned recording unpinned. The pins apply to rehearsing the solution. Players starting a new attempt get the current pool.

Rewinding to the first move keeps the recording and its timing edition. The editor sends the whole line and a separate solver cursor. The [author](rust/server/src/native/matches/puzzles/solution/author.rs) opens the recorded position before replaying that many steps. The opponent’s stop counts their decisions separately. Repeating the original move keeps the rest of the line. A different move replaces the suffix, which you can undo.

The checker executes every recorded defense and solution under current rules. Timing versions and any existing `resumeTiming` markers describe the recording. Reopening or extending a recorded line preserves its timing, including an omitted version. A move can still be legal under a newer edition while selecting a different ability. The published edition and share link remain intact. If a rules fix makes a move illegal, repair the line in the editor and check it again before publishing.

Edition 13 treats a copied strength boost like a printed boost on its recipient. Earlier recorded solutions can contain explicit passes during initiation or approach that Smart now skips. The reader preserves those stops while playing back the old solution. Fresh attempts use current timing. The browser leaves the edition off a blank line and keeps the edition from the first offer, even when the opponent moves first. The server uses that edition to read and write selectors for copied abilities. For instance, a one-credit pump can refer to different programs hosted on the same Baba Yaga.

Release #404 (`931af8d33`) is the earliest rollback that understands edition 13. It reads both selector formats and still starts new recordings at edition 12. Deploy the reader everywhere before enabling the newer writer.

The solution walkthrough shows a queued answer at the step where the solver chose it, once the engine confirms it took effect. A canceled or unused answer appears as a priority pass. Opponent decisions stay private.

Change the ID and edit the position. Check it as often as you like before publishing.

```sh
npm run puzzles:check -- /tmp/new-puzzle.json
npm run puzzles:import -- /tmp/new-puzzle.json
```

- **Check** needs no database. It checks fields, cards and placements, replays every solution to a win and verifies the replies on every defense. With no filename it checks all the positions bundled for the initial migration. To build a solution, start with `"moves": []`. When the checker reaches a missing or unmatched move, it prints the available commands as JSON objects. Copy the chosen object into the array and check again.
- **Import** runs the same checks and publishes one puzzle. Reimporting an identical puzzle is safe. A different puzzle requires a new ID. Reload the browser to see newly published positions. No build or server restart is needed. Daily picks rotate through the current catalog, so adding a position can change today's picks after a reload. Solves stay attached to their puzzle IDs.
- **Database selection** follows the checkout's `./postgres` helper. Setting `DATABASE_URL` directs export and import to that database. Import requires a trusted author with write access. Public game replicas can only read the catalog. Players start official puzzles by ID. Signed-in authors can submit [private drafts](#build-and-share-a-puzzle) separately.

Check and import list and ignore unknown fields, including extra fields on targets, installed cards, intel, moves and card references. Review that list for typos before publishing. Only supported fields are published and exported, so keep the original file if your editor stores extra data. Unsupported target or move kinds, invalid values and lines that fail verification still prevent publication.

## Designing a position

Use the [original positions](puzzles/catalog.json) and [expansion](puzzles/expansion.json) as examples. Choose a permanent lowercase hyphenated ID. Use the final ID before checking the solution. It can affect the seed. The [catalog importer](rust/server/src/native/puzzles/catalog.rs) reserves IDs of the form `user-<UUID>` for community puzzles.

- Use card IDs for the inventory and artwork. List decks from the top and ice from innermost to outermost. Ice defaults to rezzed, root cards to unrezzed. Give cards their starting counters explicitly. Starting cards do not trigger install or score effects. Inventories need no constructed deck size or ban list.
- `side` identifies the solver (`"corp"` or `"runner"`). `active` identifies the side whose action phase opens the puzzle, after any mandatory draw. Omit it to start on the solver’s turn. `clicks` is the active side’s remaining clicks.
- `turns` allows 1 to 5 solver turns and defaults to 1. With `"side": "corp", "active": "runner", "clicks": 2, "turns": 1`, the Runner starts with two clicks and the Corp still gets one full turn. Leave enough cards for subsequent draws.
- `timing` can set `stops` and `manualWindows` for either side. For example, `"timing": {"corp": {"stops": {"payment": "always"}}}` asks the Corp to choose payment sources whenever the cost has more than one legal split. `payment` and the Runner’s `program-install` take `smart` or `always`.
- [Turn history](puzzles/turnHistory.ts) uses the match’s `flags` and each copy’s `marks` and `installed` fields. An identity or scored agenda can be an object with `id` and `marks`. The [opening turn number](puzzles/types.ts) used for a card’s install and once-per-turn stamps is the match’s `serial`. Set these independently of earlier action counts.
- `abilitiesUsed` uses the [saved position format](rust/rules/src/puzzle/history.rs). Each entry has a `copy`, an optional `mode` and a positive `count`. The copy uses the same [one-based locations](puzzles/locations.ts) as recorded puzzle moves, including hosted cards. For example, `{"copy":"remote1.root.1","mode":"gain","count":2}` records two uses of the first card’s gain ability in Server 1. Totals in `flags` include these uses. Omitted totals are inferred. Loading history never spends clicks or repeats effects.
- Store removed copies in the owner’s `other` pile with `marks.removed` set to `1`. For example, if the first entry in `corp.other` is `{"id":"petty_cash","marks":{"removed":1}}`, its earlier action is `{"copy":"corp.other.1","count":1}`. The `corpRemoved` and `runnerRemoved` selectors exclude cards temporarily set aside or resolving.
- [Targets](rust/rules/src/puzzle/position.rs) count new scores or steals, optionally by card and server, or opposing installed cards trashed by the solver. Points targets use the actual agenda threshold including modifiers. Flatline targets require a flatline. A different win or the end of the last allowed turn misses the goal.
- Record only the solver's decisions in `moves`. [Watch solution](rust/server/src/native/matches/puzzles/solution.rs) plays the line in a separate game and shows only the solving seat's view.
- Official catalog entries require two `hints` and an `insight` explaining why the line works. Fill in any blank fields before importing a player’s JSON export into the official catalog. Players see the insight after solving.
- Exercise plausible mistakes and alternative solutions. Run `npm run puzzles:check` from `game/` to check bundled lines. The [native solution tests](rust/server/src/native/matches/puzzles/solution.rs) also cover duplicate cards, redirected runs and solver-only playback. Rerun the affected checks after changing rules or AI behavior.

## Recording moves

Puzzle decisions use the [portable move format](rust/server/src/native/matches/puzzles/solution.rs). For example, the first move in Pocket Change plays the copy of Petty Cash in Archives.

```json
{ "kind": "play", "actor": "corp", "card": { "id": "petty_cash", "uid": "archives.1" }, "credits": 3 }
```

The [recorder](rust/server/src/native/matches/puzzles/solution/menu/record.rs) saves the actor, card, target, mode and cost when applicable. It checks that the recorded move identifies the same [legal choice](rust/server/src/native/matches/puzzles/solution/menu.rs) when the line plays back. Button order and translated captions can change without affecting the move. Most card references need only the print ID. When two plays look identical, a portable `uid` identifies the card by its location at that step. Positions start at 1. For example, `remote1.root.2` means the second root card in Server 1. A face-down card uses its public server, zone and position.

If a choice reveals multiple copies without a board location, `top.3` means the third position in a revealed deck segment. For a search that hides deck order, `copy.2` identifies the second matching print in the search result. Resorting the buttons leaves the copy reference unchanged. The reader still accepts older `pick.2` references. These references belong only to that puzzle step. The replay shows the revealed card without a private copy ID. When you select several cards at once, the editor records the choices in order and stops if another decision interrupts them.

Each object must match exactly one legal decision. The game regenerates localized captions and plays the opponent’s turns. If even copy locations leave several choices with the same replay description, the editor adds a `variant` based on the exact ability, payment and visible alternatives. Keep it with the move. It survives a change of seed or display order. If the engine changes the underlying choices or their distinguishing details, you may need to record that step again.

An optional `bundle` preserves the selection made with a button. It can include an ordered list of portable choices or card references such as `{ "slot": "rig.2", "id": "unity" }`. Both seats use the ordinary game rules to validate and apply the selection. Older recordings with separate steps still play.

A Runner opponent’s reply can bundle a `runServer`, `rigHost`, `iceHost` or `gripBreak`. Hosts use one-based card slots. Unrezzed ice uses the slot alone, such as `{ "slot": "hq.ice.2" }`. A `gripBreak` lists `cards` in payment order, the encountered `ice` and zero-based subroutine indices in `subs`. For strength alone, omit `ice` and use `subs: []`. If the selection is no longer legal, the game skips the reply before spending anything and checks other replies or lets Architect choose.

When you record a solver move, the editor and live table use the [same encoder](liveMove.ts) to identify the exact subroutines you selected on the displayed ice. The recorder saves their positions so playback can find them again on a reconstructed board. It saves the solver’s shortcuts as individual decisions so you can step back through them.

When the Runner encounters ice during access, a break or grip payment can target `{ "slot": "encounter.1", "id": "herald" }`. The slot exists only during that encounter. The reply matches the ice design and the occurrence of the prompt. The recording contains no position in the Corp’s hand or deck.

If the same ability triggers for several public cards at once, an `ability` move records the `source` and the chosen `target`. For example, when Ob trashes several rezzed cards with Mutually Assured Destruction, select the card whose rez cost you want to use first.

A `timing` step sets the actor’s policy for one [window or choice](engine/timing.ts). For example, `{"kind":"timing","actor":"runner","window":"initiation","policy":"always"}` makes the Runner stop at the start of a run. A `pause` step specifies `when` (`"next"`, `"all"` or `"program"`) and a boolean `enabled` along with the actor. These steps must change the current setting. Record any extra plays or passes they enable in sequence. For the Runner, `"program"` asks which installed programs to trash on the next program install. **Install & trash programs…** records the review with that install. The editor records the confirmed selection as a separate move.

Use `{"kind":"timing","actor":"runner","window":"payment","policy":"always"}` to ask the Runner about each flexible payment. Change the policy to `"smart"` to resume automatic payments when the source doesn’t matter. Older recordings can express this preference as a `pause` with `"when":"funding"`. Solver settings and payments appear in `moves`. For the opponent, record them as `decisions` at the matching prompts.

A `pay` move names the first source and its contribution. To record a whole split at once, include `remaining` with the other contributions in the offered order, even zeros. Each entry has `account` (`run`, `card` or `pool`), `credits` and, for cards, a `source` reference. Without `remaining`, the move answers only the current source. Watch solution supplies the original payments for the two unchanged early editions of Service Entrance and Leapfrog.

## Planning an opponent reply

The editor writes a list of `decisions` alongside `moves` on each line. Keep the recorded `at` address, which identifies the turn, active seat, phase, occurrence and relevant timing window, question, server or ice copy. The opponent’s opening uses `at.turn: 0`. The solver’s first turn and the opponent’s following turn both use `at.turn: 1`, with `at.active` distinguishing the two. The solver’s move number is only for navigating the editor. An extra credit action before a run still allows a reply at the same approach. Changing the starting inventory can change copy IDs and require recording replies again.

Each decision can have a `move`, a strict `when` test using the condition language below, and `repeat: true` for later visits to an ice approach. Omit `move` to delegate that branch to Architect. The game keeps paths that chose the same response eligible for a later fork. A new matching decision takes precedence over repeating an earlier one on the same path. Publication replays each opening against the competing lines and requires every authored reply to be reached.

Set `"defense": true` alongside `moves` on the first line or any entry in `alternatives` to [respond to a mistake](#respond-to-a-mistake). Include at least one explicit opponent move. The line can end before the next solver choice or on a missed goal. Omit `defense` on winning lines. At least one is required.

### Action plans between turns

Existing official plans use `replies` and optional `preferWhen`. Imports keep those semantics. All lines in a puzzle must use the same format.

Add `replies` alongside `moves` when a specific opponent response matters. This example spends the Corp’s three clicks on a purge after the Runner’s first turn.

```json
{
  "replies": [
    { "turn": 1, "clicks": 3, "move": { "kind": "purge", "actor": "corp" } }
  ]
}
```

- `turn` counts completed solver turns. Use `0` for the opponent’s opening when `active` differs from `side`. `clicks` is the opponent’s remaining clicks at the start of an action. Each pair can appear once per plan, with up to 24 replies. Use the same structured move format as the solver. Architect handles reactions and all other decisions.
- For different replies, add `alternatives` with up to seven more objects. Each contains `replies` in play order and its own complete `moves` from the starting board. All plans must start at the same `turn` and `clicks`. The library keeps the scripts and their selection rules private.
- Checking and importing replay each line with its plan first among ties of the same kind. Every plan must be selected and every scripted move must match one legal choice. A missed window, duplicate plan or unreachable demonstration fails the check. A `defense` with `preferWhen` is eligible only when the preference matches.
- Test the same opening against every plan. Give players enough information to prepare for each, and a visible cue before their responses must differ. Try swapping the responses to check that the choice matters. The checker verifies the supplied lines without searching for other defenses or shortcuts.

### Choosing between plans

Put `preferWhen` alongside `replies` on any plan. At the first reply window, Architect considers only plans with a legal first move. A matching preference takes priority over all other legal plans. Here is the preference on the Cordon plan in Branch Office.

```json
{ "preferWhen": { "zone": "rig", "card": "fermenter", "equals": 0 } }
```

Without Fermenter the Runner cannot afford the steal under Cordon. With Fermenter, Cordon and NEXT tie. The game randomly picks the first plan in the tie order when you open the puzzle. Restarting the same attempt moves the start of that order past the last plan played. A fresh attempt starts with a random choice. Repeating an opening after an ordinary rewind keeps the same tie order.

Match Point gives Cleaver priority if Flyswatter is gone, or if Akhet is protecting an unadvanced Lightning Laboratory.

```json
{
  "preferWhen": {
    "any": [
      { "zone": "ice", "server": "remote1", "card": "flyswatter", "equals": 0 },
      { "all": [
        { "zone": "ice", "server": "remote1", "card": "akhet", "atLeast": 1 },
        { "zone": "root", "server": "remote1", "card": "lightning_laboratory", "counter": "advancement", "equals": 0 }
      ] }
    ]
  }
}
```

Use one comparison (`equals`, `atLeast` or `atMost`) with an integer from 0 to 9999. Combine comparisons with `all` or `any`. Each group takes 1 to 8 children, with up to 4 levels of groups and 64 nodes per preference.

| What to compare | How to select it |
| --- | --- |
| Number of cards | Use the [intel zones](#goals-and-starting-intel) and optionally `server`, `start` and `count`. Select the range first, then filter by `card` (the print ID). For example, `{"zone":"rd","count":3,"card":"hedge_fund","atLeast":1}` checks the top three cards of R&D. |
| Total counters | Add `counter` to an installed or scored zone. This sums counters across matching cards. For example, `advancement` measures counters placed on the card. Only use `count: 1` when you want a single slot. |
| Player resource | Use a side and a numeric resource, for example `{"side":"runner","resource":"credits","atMost":3}`. Either side can have credits or clicks. Only the Runner has tags. |

Slots start at 1. Decks start at the top and ice starts nearest the server. Without `hosts`, a selector counts only the top-level cards in its zone. In `rig`, `ice` or `root`, add up to four host steps, starting at the board. Each step matches an `id`, a `position`, both or any host (`{}`). Apply `start` and `count` separately to each matching host’s cards, then filter by `card` and add the results. Stored cards count toward card totals. Counter conditions require hosts that hold installed cards. A missing host never matches, even for an absence check. An empty selection on an eligible host gives zero cards or counters. To require a card with zero counters, combine a presence check with the counter check. A condition on a nonexistent server never matches.

**Intel** describes selected facts from the starting position. **Conditions** read the full live board at the reply window, including hidden cards and deck order. Give players enough intel to plan for the possible replies. **Moves** still use the acting seat’s legal choices and replay references for individual copies. The ordinary AI and the solver’s playback keep their usual perspectives. No move history, replay UID or solution steps are used to rank plans.

Once selected, the plan stays in effect. If no first reply is legal or a later reply becomes unavailable, Architect plays normally and skips the rest of the script. Undoing the choice restores an undecided position. Before a choice, **Watch solution** uses the first plan in the tie order. If that plan or the selected plan is a defense, it uses the first recorded win.

## Goals and starting intel

The game generates the localized goal from `target`. Set `kind` to `score`, `steal`, `trash`, `points` or `flatline`. For a score, steal or trash, `count` defaults to one. Add `card` to require a specific card ID or `server` to limit where a score or steal counts. The displayed goal follows those restrictions.

Read the opening board from the solver's seat. Use `intel` for facts they need but can't see, like the identity of an unrezzed card or whether a once-per-turn ability has already fired. Skip open servers, visible resources and facts the goal already gives away. Put tactical advice in the hints.

The facts under **Starting position** stay the same as the solver plays. This example asks the Runner to steal a specific agenda from R&D and discloses the top three cards in order.

```json
{
  "target": { "kind": "steal", "card": "orbital_superiority", "server": "rd" },
  "intel": [{ "zone": "rd", "count": 3 }]
}
```

| Field | What players learn |
| --- | --- |
| `zone` | Select `hq`, `rd`, `archives`, `grip`, `stack`, `heap`, `rig`, `corpScored`, `runnerScored`, `corpRemoved` or `runnerRemoved`. Use `ice` or `root` with a `server` such as `hq` or `remote1`. |
| `hosts` | Follow [one or more hosts](#start-with-hosted-cards) in `rig`, `ice` or `root`. Each step requires a `position`. Add `id` to disclose the host’s name. Omitting `id` keeps the name out of the clue. |
| `start`, `count` | Select a range in setup order, within the last host when specified. Position 1 is the top card of a deck or the innermost ice. Omitting both selects the whole zone. |
| `show` | `cards` (default) names the cards and preserves the order of decks, ice and hosted cards. `contents` names them without showing their order. `types` gives only card types and quantities. `count` gives only the number of cards. |
| `counter` | Name one installed card and show its `advancement`, `agenda`, `credit`, `power`, `virus` or `badPub` counters. For example, `{"zone":"rig","start":2,"counter":"virus"}` selects the second card in the rig. |
| `side`, `resource` | Show either side’s `credits` or remaining `clicks` or the Runner's `tags` or `mark`. For `mark`, exactly one central must be marked in `flags`. |

Omit `intel` if there's nothing to disclose. Check the range carefully before sharing a position. A bare `{"zone":"rd"}` reveals the entire deck in order. The browser library receives the selected facts and a sorted set of card names for search. The JSON export includes every card and its location.

Standard goals, facts and the moves in **Watch solution** work across all game languages. Add a plain string among the facts for a special rule or a clue about an earlier turn. Custom notes, titles, hints and insights stay in the author's language unless the language pack contains a translation. The bundled puzzles include those translations.

## Catalog and saves

Each [catalog row](rust/database/sql/baseline.sql) has a permanent `id`, a generated `ordinal` for publication order and a `jsonb` puzzle `definition`. PostgreSQL checks that the definition has the same ID. Exported object keys can change order. Decks, ice and moves are arrays and keep their order.

On an empty database, the [Rust initializer](rust/database/src/native/schema.rs) creates `puzzle_catalog` and seeds the [initial positions](puzzles/catalog.json) and [expansion](puzzles/expansion.json). The [managed runtime role](rust/database/src/native/schema/managed.rs) has read access. After that, the database owns the catalog. Restarts and repeat deployments preserve edits and imports. Changing a bundled file alone has no effect on existing databases. Publish new positions through the [importer](rust/server/src/native/puzzles/catalog.rs) and make corrections to published data with a separate migration. Keep the starting board, turn limit and target fixed for each ID.

The first database-backed catalog preserved the original 44 puzzle IDs. At the time of the change, the preceding release could resume those attempts. New puzzle IDs required a build with catalog support.

The match store opens the latest retained attempt for each player and puzzle. Earlier results keep their solve flags and solve times. The saved board carries the goal, count and turn limit for recovery and rewind. Older boards without a limit still last one turn. A solve without a timestamp still counts in the library. Hosted match and recording limits apply.

The [match store](rust/server/src/native/matches/store.rs) updates `puzzle_stats` in the same transaction as the move. Each row has an edition, a hash derived from that edition and the player’s identifier, a solve flag and two retry counts. Repeated saves add only the increases in those counts. The [public stats query](rust/database/src/puzzles.rs) reads this table independently of match history.
