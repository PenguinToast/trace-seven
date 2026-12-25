# Replays, live recovery and saved game compatibility

## What ships today

- For a game update, check [pending decisions](#an-update-while-someone-is-choosing) and [run both recovery checks](#checking-an-update).
- For a new ability or interaction, follow the [native checkpoint and disclosure rules](rust/README.md#native-checkpoint-format) and test [record visibility](#evolving-replay-records).
- For an old backup, check [conversion requirements](#upgrading-stored-recordings). The [portable file format](#portable-file-format) has a separate importer.

Rust stores playable games in `native_matches` and `native_steps`. A [signed checkpoint](rust/README.md#native-checkpoint-format) restores the private position, active abilities and outstanding decision. Playback reads only recorded facts visible to the viewer. Historical games and closed rooms use authenticated `native_archives` recordings, including retained forks, results, puzzle snapshots and original sharing grants. A recording without a playable checkpoint supports authorized history only. The server never invents missing moves or replays inputs to reconstruct that position.

Use the [native recovery procedure](deploy/README.md#native-database-recovery) for a managed restore. The browser still exchanges [version 3 replay files](#portable-file-format). That version identifies a playback format. TypeScript examples below describe the reference tests and earlier storage layouts.

New finished views carry an optional `winCondition` code alongside the recorded `reason` caption. Playback keeps the original wording. Progression and match controls use the code, and [the result reader](outcomes.ts) recognizes captions from older recordings. Resource receipts identify a single source card only when the viewer can already see its name. Older receipts without this ID remain separate from card destinations. The log stores structured events. The browser renders them in the selected language. A spelling flag preserves historical English variants when needed.

New boards link resource changes, board effects and fired ice instructions to events visible to that viewer. An action key identifies a single public invocation across seats. An opaque `eventId` distinguishes each individual outcome within it. Two identical payments can belong to different breaks during the same activation. Recovery preserves both links.

Native resource receipts also carry an opaque `transactionId` for each individual debit or credit. One event can spend several accounts. Match each receipt by this identifier when comparing authorized perspectives, even when two charges are equal. Older tapes retain their original receipt order. The source of a payment, its target and the account that funded it each have their own visibility. A caption alone cannot authorize a native receipt to reveal a card.

The match log can show one activation cost when a click and credit charge share a public invocation and copy. A replay paused at target selection still shows just the click. Once payment completes, both receipts remain available under the combined caption. Effects, later activations and the recorded history retain their own identities.

Each new event and resource receipt records its own `cause`. A cause identifies a card, several contributing cards, a game rule or a parent event. An event cause has the form `{ kind: 'event', event: n }`. A card can link to its particular play through `playEvent`. A link can reach beyond the current window. A source may be visible to only one seat while a cost resolves. The other views receive a single anonymous marker for concealed sources, with no card ID, copy handle or count. An authorized view gets the card design and a copy handle when safe. Later reveals leave earlier entries unchanged.

Decision-local `statChanges` record the target, previous value, new value and cause. An empty array means the decision recorded no changes of this kind. The rules report continuous modifiers at decision boundaries and preserve explicit intermediate changes such as a hand limit increase followed by core damage. A change to a private value is omitted from unauthorized views. An agenda award or forfeit carries its own point value. Counter loads, click costs and refunds retain their individual action links. The match log and board animations consume these same records.

These fields are optional when reading v3 recordings. Continue from the recorded facts, including any open prompt. Never fill gaps by matching neighboring entries or counter changes. The live rules tests and `npm run audit:log` check new causes, local references, explicit sources, private handles and the costs and results declared by grouped actions.

A public card that holds recurring credits carries `recurringCredit: true` even when its balance is zero. A Stealth source also carries `stealthCredit: true` whether or not its credits recur. A host borrowing an identity's credit ability keeps its own subtypes. The amount remains in `counters.credit`, and payment receipts identify the card by `bankUid`. Older boards keep the credit display supported by the markers they recorded.

Score areas record attachments with the same visibility rules as other hosts. A public condition carries `hostedCondition` and any nonzero `pointsModifier` it contributes to its host. A scored card carries its effective `points` if its value changes or a condition modifies it. Never infer a missing condition from a historical score. When a card moves from hand to a host facedown, only its owner's view and the full-information view retain `fromHand` on the move receipt. Everyone else sees the new hosted slot.

A hidden attachment can carry `hostedSide` so its sleeve matches its owner even on the other player's card. This adds no printing or title. For older boards without the field, the viewer falls back to the immediate host's side. An encounter during access uses the temporary public handle for subroutine breaks and replay captions. Keep the original pile handle private.

When a Corp deck card enters Archives, the Corp and full-information trash receipts record its orientation at that moment. Ordinary trash events carry an optional `facedown` flag. Sabotage already records the private names in HQ then R&D order, with all R&D losses facedown. The Corp animation uses only those receipts. Later Archives reveals can change the pile, so a recording without orientation keeps the original trash animation. The Runner and public spectator receive no private printing or deck handle.

In the TypeScript reference engine, pass the public event reference and the role (`cost` or `result`) to `g.trash` when a direct trash pays for or completes an action. Carry that reference through any suspended choices. The trash points to its parent event and keeps its own identity. Reactions and cards lost with a host keep their own entries. Older trashes and prompts can lack the link. Display those trashes individually. A hosted install or move records the destination host’s handle. Resolve its location and visible name on that viewer’s board at the time of the move.

The match log shows recorded click costs on the action line in both player and spectator views. A repeat count applies to the whole line, including its cost. Refunds and extra run tolls keep their own entries. A play or install keeps its cost through replacement and funding choices until its public event is recorded. Older games show the costs they recorded. The viewer never assigns a click to a draw or install based only on the change in a player’s balance.

TypeScript reference effect handlers append the public source to the outcome. Use `g.attribution(target)` for a new outcome that names its target. The current ability carries the source and its audience across choices, nested reactions and cold restores. A self-effect needs no second copy of the title. When one card grants a play, the play names the granting card. The played card owns its effects and later notes. A direct access names its source for viewers entitled to see the access. Ordinary accesses belong to the breach. Run traversal, paid windows, access decisions and automatic cleanup have their own scope. Keep delayed triggers and special costs with the card definition.

Payment and the action’s optional `price` receipt share a [price quote](engine/priceDetails.ts). Use the card’s cost or modifier hook for passive effects. The engine checks that the signed contributions sum to the rule’s adjustment before applying the zero floor. It combines hidden contributions into one anonymous amount, applies increases first and caps discounts at the remaining cost. A missing contribution is an error. Suspended payments retain the public printings and applied amounts. A card that exchanges another payment for a rez discount reports its actual saving.

The receipt carries the starting cost, the amount paid, the applied modifiers and any additional rez cost. Corp installs start from the public installation fee. A hidden rez cost is linked only when the rez succeeds. Funding accounts stay in the resource ledger. Replay displays the recorded receipt without recalculating prices from the current board.

On every change to stored credits, `bankUid` identifies the public copy holding them at the time. This includes loads, recurring refills, withdrawals, payments and expiry. The account can differ from the card that caused the change. Private accounts omit the handle. Earlier records may lack it even for a visible card.

[Historical card captions](engine/legacyCardCaptions.ts) recover public card names from exact, reviewed templates when promoting a replay or displaying an existing structured message. The viewer’s language determines the printing. Supplied arguments remain literal, and the recording retains its original English wording.

The [shared link reader](engine/recordedLinks.ts) restores event references for TypeScript saves and browser replay files. In a compact board, `via` means that the event or resource change uses the same card as its immediate cause. The marker specifies the original disclosure and role (print only, source copy, identity or funding account). Each new event carries its own cause. A resource debit can borrow a disclosed source from its parent event. Older receipts can refer to a caption by its exact ordinal. A different payer, a hidden source or a source outside the window keeps its independent representation. A trash with a cost or result role identifies its owner through the event’s cause. A paid boost links to its payment through its cause.

An unreadable format, move or position raises `ReplayReadError`. When the server advertises a different browser build, the tab can reload a personal, shared or admin replay at its bookmark. It records the attempt in session storage until the browser and server agree. If automatic recovery is unavailable, the deploy notice or an open dialog offers a manual refresh. Permission, expiry, transfer and size errors retain their own diagnostics. A seat link can use `step=last` or `step=last-1` until the recording resolves it to an absolute step.

A [native checkpoint](rust/README.md#native-checkpoint-format) preserves the journal and private rule state, including pending payments. Rust projects resource, click and advancement changes for each viewer when reading that step.

In the TypeScript reference format, only the recorded board for each viewer stores the completed decision’s resource, click and advancement changes. Recovery uses those records until the next decision resets them. Pending payments and other unfinished rule state remain in the private save. Earlier images with a second ledger still load. The reader also accepts separate payment and movement links and withdrawals that used the debit’s source handle for its account. Reading a link leaves stored positions and checksums intact.

The browser decides which entries to combine, how to label subtotals and which details to expand. These choices stay out of recordings. Older downloaded files remain readable. The log omits unlinked legacy resource details and shows unlinked ice instructions separately. The [match log audit](CHECKS-archive.md#match-log-ownership-checks) checks attribution in new games.

A play can have a result that becomes known on a later move. Fully Operational records its repeat count after the first effect resolves. The note’s optional `playAt` points to the play in that viewer’s transcript. The [match log](ui/table/logReceipts.ts) adds the note to the play’s caption when both entries are visible. Earlier replay steps still show the original play. Without a matching play or link, the note stands alone.

**Rejoining a table** · The [live log](ui/table/useLiveLog.ts) starts with the last 64 recorded steps and the preceding board for context. The [server](rust/server/src/native/matches/timeline.rs) checks the branch and viewer on every request and sends only that perspective, without moves, menus, decklists or deck order. The browser uses the same projection as replay and retains the resulting lines and details. The board shows the available captions in batches of 32 as you scroll up. When you reach the earliest cached entries or open the full log, the browser reads the remaining history in forward pages. Both views share these pages. A failed read leaves the recent entries available and offers **Retry**. New moves append locally while history loads. If an update skips moves, the hidden log marks unread activity and suppresses the incomplete preview. In a replay with both hands visible, the selected seat determines which draws you can inspect throughout the log, including after a seek or board flip.

A rewind, gap or change of perspective starts a new read. A disconnected spectator retries after the new connection receives an authorized board. During a rolling deploy an older server may return captions alone. The browser keeps any details it already received. Paging bounds the data sent to the browser, while the [native reader](rust/server/src/native/matches/timeline/storage.rs) checks the branch and materializes the page with its preceding context.

### TypeScript reference storage

The following cache behavior and table layout apply to the reference tests and earlier backups. [Migration 29](deploy/README.md#older-backups) retired the original tables. For the current database, see [Resuming a live match](#resuming-a-live-match).

The [rewind picker](server/history.ts) caches the decision captions and visible log entries separately for each match and perspective. On a rewind, it keeps the common sequence of recorded revisions and drops the abandoned suffix. A recording rewrite changes the epoch and discards the whole entry. The picker recalculates which decisions can be undone for free on every request.

For playback, history and detailed log pages, the [reader](server/boardStorage.ts) verifies the full checksum of each position it projects. An incorrect visibility mask can reveal a card for just one move, then disappear when the card leaves the zone. A valid final checksum cannot establish that earlier positions were safe to show. A change to the inherited audience requires a fresh projection.

A deck list maps card IDs to copy counts. [Deck expansion](catalog.ts) sorts the IDs before the [match](engine/match.ts) assigns each copy a unique ID and shuffles the array using the game seed. AI simulations use the same inventory order with their own randomness. [Recovery](engine/restore/position.ts) reads the saved order of each pile. Reordering object keys must leave the deal and subsequent draws unchanged.

The [canonical JSON reference](stableJSON.ts) sorts object keys recursively and uses native JSON serialization. Array order is significant. Object keys that are JavaScript array indices come first in numeric order, followed by the remaining keys in UTF-16 order. For example, `"2"` precedes `"10"`, and both precede `"01"`. One-off recovery uses the reference encoder. The [archive encoder](server/positionJSON.ts) reuses field order and scalar UTF-8 encodings on live writes. It reuses object and array fragments only when the input positions are immutable. SHA-256 consumes the full buffer before the next position can overwrite it. The picker still counts UTF-16 code units. The [compatibility tests](tests/server/playback.test.ts) check the original v3 format and rejection of an intermediate visibility change. No recordings need conversion.

The [compact replay writer](engine/playback.ts) reuses visible cards, players and servers within one recording and perspective. It counts every encoded delta and the full UTF-8 size of every expanded board, even when a delta is empty. Both totals have a 32 MiB limit. Only the sizes of unchanged fields are cached. Live views, log redaction and expanded legacy views use independent copies wherever controls, deck order or captions can change.

The rewind picker can supply already verified positions to a recent log on the same seat's surviving branch. The [log reader](server/archiveLogs.ts) matches the actual timeline links, applies private card masking and the playback field restrictions, and folds any missing suffix. When history advances past an open log, its verified positions also fill gaps in the next page. Without a usable cursor or starting position the reader starts from the opening deal. See the [cache limits](monitoring/README.md#typescript-archive-caches) and [local timings](CHECKS-archive.md#cold-expansion-and-logs-after-rewind--december-9-2026).

| Layer | Contents | Used for |
| --- | --- | --- |
| PostgreSQL `matches.data` | Seats, decks, seed, scenario, current head and branch, result, recovery build ID, sharing grants and replay links | Finding a match, authorizing access and setting up recovery |
| `steps.frame` | One move and one [position delta](engine/stateDelta.ts), plus the producing build, parent revision, reversibility, SHA-256 position hash and any offer fingerprint or extra decision detail | Playback, inspection, rewind and live recovery |
| `steps.key` | Always null | Unused column retained for schema compatibility |
| `decisions` | Turn, phase and AI memory references. A discarded step can keep its caption here after its frame is cleared. | History index, rewind and AI recovery |
| Replay RPC and download | Plain or gzipped version 3 JSON with one authorized perspective, an opening board and a sequence of moves and board changes | Read-only playback without a rules engine or the original action menus |

The optional `cardBacks` object contains the public design names for `corp` and `runner` from the match seats. Every perspective uses the same pair. A missing or unknown back displays as Classic.

The optional `printings` header maps canonical card IDs to [printing codes](poolPrintings.ts). The owner selects the printing when readying up or starting solo. Corp and Runner designs have distinct IDs. [Replay collection](engine/replayPrintings.ts) includes a choice only if this perspective saw the design on this branch. Unknown codes are discarded. With no saved choice, the seat’s pool determines the art. Each viewer still sees current text in their own language.

The optional `cardAnimations` header maps each seat to public choices from the [design catalog](cardAnimations.ts). For accounts, ready and solo requests accept only valid card and design pairs and omit unearned designs. New guest deals and rematches omit both personal card backs and animations. Matches already dealt retain their choices. Playback neither checks current ownership nor awards achievements. Private unlocks and pending goals stay out of recordings. A seat publishes its selections independently of its deck or hand. Every perspective uses the playing side and card ID from the public play event. Imported files discard unknown choices. Older recordings and cards without a choice keep the standard reveal. Neither header contains images or card instance IDs.

[The writer](server/matchStore.ts) inserts the [position delta](server/boardStorage.ts) once at each decision boundary. Automatic actions can resolve within a step. Accepting the next move leaves its parent untouched. A branch after rewind points at the restored revision even when there is a gap in the database sequence.

For the corresponding native frame format, see [Rust checkpoints](rust/README.md#native-checkpoint-format) and the [storage comparison](rust/PERFORMANCE.md). The following details apply to the v3 reference writer.

A position contains two kinds of data, updated together in one delta.

- [Observable facts](engine/observables.ts) include the board, calculated values such as ice strength, reveals, log messages and event coordinates. A shared value appears once. An audience mask records who can see a private value or which version they see. For example, the Corp and an omniscient viewer know a card in HQ. The Runner sees an anonymous slot until an authorized reveal. Spectators have their own handles. Closing spectator access removes that audience from subsequent positions.
- [Private rule state](engine/restore/engineState.ts) includes hidden zones, card references, the random cursor, the open decision and active abilities. The engine takes balances and rolling transcripts from the observable facts. Terminal positions need only the recorded facts. Earlier positions support permitted rewinds until the [reopening deadline](#retention).

**Replica handoffs** · Each replica keeps up to 64 recent games and their materialized positions in memory. A replica one move behind can advance from the head row alone. For a larger gap the server follows the missing parent links in one query. A rollback discards the affected cache entry. A rewind starts a new branch. For the direct parent of a matching live head, the server compares the stored step with the retained bytes, verifies the position checksum and restores the offer with fresh branch credentials. A deeper rewind, eviction or mismatch uses the saved ancestry. Lessons count links along that branch and subtract repeated practice steps to find the restored instruction. If the depth is unknown, the server reads the timeline.

**Cold reads** · A fresh replica walks the selected branch once from the opening, applies the deltas and verifies the requested position. Only the destination needs live rule handlers. The stored parent remains the basis for the next delta even when the installed build projects different facts. A cold seek also starts at the opening. Sequential exports and logs carry the prior position across batches. An open log keeps its last position for incremental reads. PostgreSQL needs no periodic board checkpoints.

AI recovery checkpoints are separate. If the checkpoint is identical to the parent's, `decisions.memory_rev` points directly to the full checkpoint on that branch. A waiting player can change timing and funding preferences without another board. The server keeps the latest values privately until the next input or rewind. [The transcript](engine/transcript.ts) keeps a rolling log plus the whole latest decision. The viewer animates adjacent positions using events and board changes. Exact timing, gestures and intermediate boards inside automatic sequences are absent.

[The reader](server/history.ts) follows parent revisions back from the head. Once the rewind target has been reconstructed successfully, the same transaction clears discarded AI checkpoints and, for unreported steps, the position payloads above it. Parent links and decision captions remain. Replay indexes are contiguous. Database revisions can have gaps. The server masks private choices and central access handles. A download contains the chosen plays visible to that viewer. The seed, live actions, timing preferences, AI memory and private rule state stay on the server.

[Submitting a linked report](server/bugReports.ts) marks the recorded path through the captured head with `steps.reported`. This keeps the frames and their decisions available through a later rewind without copying them or extending recording retention. [Admin playback](server/adminPlayback.ts) follows that line and maps the reported revision to a zero-based `reportedMove` in the omniscient replay. If the game continues on the same branch, later moves are available too. Older boards already discarded before submission or migration cannot be restored this way. The usual expiry, full-information frame and size requirements still apply.

### Timing and private choices

**Approach & pass** and **Rez & pass** each take one revision. The server checks the chosen action and records whether its follow-up was passed immediately. Only the acting player sees the shortcut in the decision caption.

If the Corp has priority between ice, the Runner’s input can carry a private fingerprint of the intended approach. It covers the destination, ice copy and rez state, position, paid choices and prices. Labels and display order can change. A plain Corp pass checks the fingerprint and the Runner’s current timing preferences. A match consumes the Runner’s pass in that same Corp revision and closes free Undo. A Corp play clears the instruction.

Recovery restores a pending fingerprint or the resulting position after a pass. The fingerprint stays private. An older interruption with no fingerprint still expires.

**Keep my pass** records the declined Smart opportunities privately for that seat and turn owner. Each later start can use a subset of those opportunities. For heap installs, the comparison includes whether the trash cost is waived and ignores changes to the programs available in the heap or rig. Comparisons for hidden Corp cards use public slots and payment thresholds. Extra opportunities, an intervening play or a timing override interrupt the pass without erasing it. Keeping a new pass replaces the saved offer. The instruction survives recovery. Older saved passes keep their stricter comparison until renewed. Cancelling a kept pass is private, costs no revision and takes effect with the next input. Either seat can cancel on the same board.

**Plan next action** sends a normal pass. The server keeps the selection in the live match while the other seat decides. A second consecutive pass checks the same card, mode, price and destinations before recording a separate ordinary action. An intervening play, including a prepared response, clears the plan. Cancelling leaves the pass in place. Rewind drops the pending action, even when it returns to the waiting board. A recorded move never needs the planned button key. Spectators and replay files omit both shortcuts’ controls and private choices.

A multiplayer **Respond** takes a revision and closes free Undo. A direct response is bound to the current decision, card copy, mode, target and price. Its caption omits the selection. When the waiting player responds first on a combined Smart menu, the position already reflects the active player’s automatic pass. A game waiting for an explicit decision instead stays at that stop on recovery. An intervening play at such a stop clears the selection and lets the responder choose again.

**Prepare** is private to the waiting seat. Selecting, replacing or cancelling a response updates the same revision, without notifying the opponent or changing free Undo. Only the final setting accompanies the next input. The [private timing fields](rust/server/src/native/matches/timing/preparation.rs) identify the chosen play by card, mode, target and price. A separate fingerprint binds it to the offer and destination. A remembered pass keeps the declined abilities and any public facts needed to tell whether the opportunity changed. Recovery restores the pending instruction independently of button keys, display order and captions.

A preparation can survive a plain handoff or a pending cost or target prompt. Once a prepared action takes effect, the new frame records its consequences. A fulfilled play or pass closes free Undo. A prepared pause protects the same hidden information as **Pause next**. Rewinding cancels any plan on the restored branch, including one originally prepared at the target position. Spectators and exported replay views omit both the menu and the selection.

### Tracing an outcome

Start with `event.action` or the finished board’s `resultAction` to identify the invocation. Use `event.cause` or `resultCause` for the immediate cause. A [card action](types.ts) describes one invocation. Its `id` identifies the print, `uid` the original public copy and `kind` a play, ability or subroutine. Compare `key` within the same match branch. It stays the same across viewers, suspended choices, nested interruptions and reloads. Invoking the same copy again gets a fresh key. The match generates it independently of the shuffle sequence, copy handles and captions. If an effect plays another card, the new play can also name its parent in `grantedBy`.

The match keeps the action in the resolving scope, including runs, delayed plays, lasting modifiers and damage awaiting prevention. A self-trash or a return to hand can end the installation while the effect still names its original public copy. Private sources get no public action key. A hidden card cannot be followed into a later installation.

[Rust reward progress](rust/server/src/native/matches/rewards.rs) follows the live game. A rewind rolls progress back to the target revision. In the TypeScript reference engine, the server evaluates the current input’s public `moveOutcomes` and the resulting game state. The [achievement evaluator](achievements.ts) keeps progress by revision and drops abandoned progress on rewind. It never awards achievements during replay or recovery. The board, log and replay receive projections of those facts. `moveOutcomes` is transient and excludes private looks.

Resolve an event reference with [eventByRef](engine/eventWindow.ts). Read earlier frames of the same branch and perspective if it has left the live window. A debit’s cause identifies the play, break, or payment it funds. A separate `fundingEvent` can identify a withdrawal. Board details and cascades use `event`. A reveal followed by a transfer uses `revealEvent`, and cleanup can name its resolution with `ownerEvent`. A standalone change retains the source or rule known at the time. An interrupted payment can precede the public disclosure of its target. Never backfill that receipt from a later reveal.

A structured caption can point to a related `event` or name the original play with `playEvent`. The winning agenda also names the scoring event. An ID stays the same when an unrelated event is hidden or another line is translated. Display offsets such as `at` may differ by seat. Older recordings can contain numeric event links and caption references such as `entry` or `playAt`. The [recording reader](engine/recordedLinks.ts) keeps those links within the original branch and perspective.

| Outcome | Link to follow |
| --- | --- |
| Points from a score or steal | The result and `agendaWin.event` point to the award. Its target is the agenda. Its cause identifies the granting play, ability or basic action. |
| Score-area addition, delayed points or a lower goal | If the addition or counter change crosses the goal, the result links to that receipt at the normal checkpoint. Project Vacheron’s last counter can win turns after the steal. These finishes have no `agendaWin`. |
| Damage and flatline | The hit retains the source captured before prevention, including a play or firing ice instruction. A fatal result points to that hit. A negative hand limit points to the discard ruling. Check the separate limit modifiers for contributors. |
| Exhaustion and sabotage | The result is caused by the attempted draw. A sabotage receipt identifies the effect and the number lost from each pile. An earlier loss from R&D does not own a later mandatory draw. |
| Runs and accesses | Success links to the specific run start. A stopped run can point to a firing instruction, another ability or the jack-out rule. A paid effect that prevents success keeps its payment link. An extra breach and its steals belong to the ability that granted it. Additional accesses from modifiers have their own count receipts. |
| Bids, prevention and delayed effects | A matching public source retains its firing event or play number. Prevention by another card has its own cause. A delayed ability keeps the original play even if that copy moves and is played again. |
| Alternative wins and objectives | Jeitinho links to the final score. Superdeep Borehole identifies the winning installed copy. A single puzzle trash, a winning Audit score and a chosen Audit payout link to their own events. Concession belongs to the conceding player. |
| Other board effects | Draws, tags, credits, installs, rezzes, movement and trashes already use the active effect, a cost or result event, or a rule. A bank identifies the funding account. It may differ from the card that granted the action. |

Basic rules, continuous modifiers and cumulative objectives can have no single card action. A replaced ice instruction keeps the firing ice as its source and can name the public replacement in `replacedBy`. Leave absent links absent. Neither a nearby payment nor another copy of the same print proves ownership.

The live AI uses the last successful run from turn state. Deck looks, changes of order and turn starts are typed observations. A look names the viewing seat, the deck and the ordered prints, without copy handles. Only that seat and an authorized full-information view receive it. The log and animation timeline use caption positions to arrange related text, payments and effects.

### Reading event history

On one branch and perspective, `eventCount` is the last visible event number. The `events` array is the contiguous tail ending there. After each move that emits events, the engine keeps the latest 18 or the whole move, whichever is larger. Captions alone never advance or shorten this window. The other seat’s private observations leave no gaps. Recorded frames preserve their own counts and tails, so the full history can be read one move at a time.

Use [boardEvents](engine/eventWindow.ts) between frames, or save an `eventCursor` and call `eventsSince`. Check `coversEvents` before carrying forward an AI prediction or complete scorecard. A gap means only the retained suffix is available. Reset on a branch or perspective change. Counts can repeat across branches and differ between viewers. Use the action key to identify a shared public invocation.

Older recordings without a count use their original caption positions and silent offsets. Resuming an old save starts the counter from the retained events on the first new move. No lifetime total is inferred for the unsaved prefix. The archived frames before that move remain unchanged.

### Access after a game

The [result screen](ui/table/MatchResult.tsx) shows the recorded win condition immediately. A points victory uses the winning seat’s target and decisive agenda when available. Lessons and campaign missions keep their own objectives. Each Heist result covers the current raid, including its rewards or the Headquarters outcome.

The finished seat snapshot includes the player’s **Totals** when available. Opening **Economy** loads the recording for the [timeline and agenda flags](ui/table/matchStats.ts). Skirmish, multiplayer and Headquarters open Totals automatically. Campaign, lessons and prep raids start collapsed. Puzzles open the scorecard on **Stats**. When totals are missing, the browser requests a scorecard as an authorized seat with `matchTotals`. It can still read a recording from an older server. Jumps use playback indexes. [Review](ui/table/Review.tsx) keeps the authorized tape, open section, selected flag or move, zoom and scroll position while visiting playback or the final board. A rewind discards that state and invalidates pending requests. Leaving the match or closing puzzle stats releases it.

The [credit timeline](ui/table/CreditTimeline.tsx) plots both pools from the opening through every recorded decision. Flags take signed values from score, steal, score-area addition and forfeit events. Decision-local point changes supply later adjustments and already exclude those events. Each flag selects its own receipt at the move where it took effect, even if several share a move. A goal change affects the winning threshold and earns no flag. Only Corp scores and Runner steals count toward **Agenda cards**. In a puzzle with points at the opening, add the flags to that starting score. Spending sums payments from the pool, hosted credits and temporary run credits. Transfers, losses and expiry are excluded. Runs count starts and declared successes, including runs redirected to another server only once. Broken subroutines count break events. Fired subroutines count instructions that began resolving, once per occurrence across any intervening decisions. Older recordings without complete receipts retain observed balances and available agenda flags but omit detailed totals.

#### Saving totals

The [native counter](rust/server/src/native/matches/timeline/storage/totals.rs) follows the authenticated branch, counting events, basic actions and run history. The [frame cache](rust/server/src/native/matches/timeline/storage/cache.rs) can carry forward a verified prefix. When it covers the whole game, the result can include totals immediately. Otherwise the result marks them pending.

An authorized `matchTotals` request or the [retention worker](rust/server/src/native/matches/retention.rs) can count the completed branch. The saved scorecard belongs to that branch. A rewind clears it and a delayed request cannot attach the old totals to the new result. An expired recording can supply only totals already saved. Earlier TypeScript recordings used [separate counters](engine/matchStats.ts) and [a background scorecard reader](server/scorecards.ts).

#### Sharing and rewind

At a multiplayer finish, [the writer](rust/server/src/native/matches/store.rs) reads each registered player’s **Automatically share my replay view with my opponent** setting. It defaults to on. Each grant lets the opponent watch and export that seat’s private view. Two grants also unlock **Both**, including both deck orders. Changing the setting affects future finishes only. A player who opted out can grant access from an individual result. A pending request from an older version still requires agreement.

A private bookmark such as `/match/<id>/replay?step=27&view=runner` requires seat access. [Share replay](ui/table/ShareReplay.tsx) creates a separate `/replay/<id>?step=27#key=<secret>` link. The move selects the starting position in the full recording. It uses the contiguous playback index, with 0 for the opening deal. The server resolves an older `move=27` link against its original branch index after checking access. The browser then writes the corresponding `step` address. The mapping travels separately from the file. The server chooses the perspective from the [stored link](rust/server/src/native/matches/links.rs). A multiplayer player can publish only their own seat, even with both grants. A solo player can publish any available perspective. Heist prep stays Runner-only.

Each player has one link per game. Any signed-in player with it can watch and download the replay. The owner can also allow guests. Replacing or revoking the link invalidates all its move URLs. Access ends at recording expiry or when a solo rewind discards the branch. Multiplayer rewind closes permanently once either seat shares a view or creates a link. Recipients keep any recording already loaded or downloaded.

For a [historical link](rust/server/src/native/matches/legacy/sharing.rs), Rust uses the original signed grants until an owner changes them. The replacement grants live in `native_archives.replay_links`. Revoking the last link keeps an empty grant set for that branch so the original key stays revoked. An existing native match takes precedence for all player access, including after expiry.

The live match stores the seat and earliest eligible parent for an instant rewind. Each decision either extends that seat’s window, starts a new one for the other seat or closes it when information is revealed. The server checks the selected parent against the active branch. Reversing an opponent’s response by agreement or seeing them undo it cannot reopen your earlier window. The multiplayer notice contains only the initiating side, number of decisions, restored turn and branch. Neither the window nor the notice is part of an exported replay.

The [native frame cache](rust/server/src/native/matches/timeline/storage/cache.rs) checks the saved bytes and branch before reuse. In the TypeScript reference store, a rewrite of retained frames must increment the match’s private `recordingEpoch` in the same transaction. This [invalidates cached games and log readers](tests/server/recordingEpoch.test.ts) even if the branch and head stay the same.

## Resuming a live match

The [Rust reader](rust/server/src/native/matches/timeline/storage.rs) follows the selected head in `native_steps` and authenticates the frames before expansion. Each [T7R frame](rust/live/src/manual/save/step.rs) binds the match, deal, formats and revision to its contents. A patch also authenticates its exact parent. A rewind restores a verified earlier position and issues fresh choices on a new branch. No recorded command runs again.

[Playback](rust/server/src/native/matches/playback/stream.rs) projects the authorized view at each recorded position. A linked report can retain a fork through a rewind. For a game copied to native storage, an [older report](rust/server/src/native/reports/pinned.sql) can still identify an archived fork when the native step is missing and the reported branch, deal, ownership and retention checks pass. This admin path grants no additional player access.

#### TypeScript reference recovery

The following codec, examples and fingerprints describe historical saves and the TypeScript compatibility tests. See [Checking an update](#checking-an-update) for the Rust checks.

[Recovery](server/recording.ts) follows the selected parent chain, verifies the SHA-256 hash of the materialized position and restores its [engine state](engine/restore/engineState.ts). The same single checksum covers the private rules, each fact’s audience, the revision and parent, recorded move, extra caption, producing build, format, reversibility and offer fingerprint. It catches reconstruction bugs such as applying a valid move to the wrong parent or substituting a mulligan for a keep. PostgreSQL is trusted. This is an accidental error check with no secret or chain of hashes. Sharing grants, retention and other mutable match metadata stay outside it. Ordinary reads check the requested position. The save preflight checks playable positions along the branch. A fingerprint in the opening also binds the position to the seed and decklists in match metadata. The server also checks the hash before projecting a recorded board for playback. A damaged position fails verification. A valid position can still be watched if the installed rules can no longer resume play.

A click action lasts until its last effect finishes. The match records the kind of action in `root.currentAction`, plus its target or attribution where needed. The active player owns the action. The turn rules count it once, after all of its effects finish. On a Corp turn an earlier Runner pass may depend on what changed during the action. Only that case needs a separate `responseBaseline` for timing.

The [position schema](engine/restore/position.ts) names the persistent parts of the game. The server reconnects card handles, installation marks, counters and encounter rows before it projects the open decision. A prior installation keeps its own marks even if the same physical card returned to play. A printed subroutine uses its print and arrow number. A granted or variable subroutine uses its named printed rule.

An icebreaker below the ice’s strength can start a combined ability as a strength boost. Its saved priority window keeps that origin through payment. For abilities defined by [combinedBreaker](engine/cards/shared/conditionalBreakers.ts), the same activation can then own the subroutine choice and break reactions. Restoring the choice preserves the boost and the credits already paid.

The match, player, card, server and run records ignore unrecognized fields on restore. The original frame still includes those fields in its checksum and remains available for rewind. An older reader leaves them out when saving the next move. Extra fields cannot define shared ownership links. Required fields, commands, commitments and supported version numbers are still validated. If ignoring a new field would change legal play, use an explicit version check. For example, `timingVersion` determines which decisions can share a priority window. A live match resumes or rewinds at the saved version. When a player selects a new action or paid ability from the saved menu, the engine accepts that choice before switching to current timing for its costs and effects. A fresh priority window can also apply the update once pending choices and prepared responses have cleared. An open payment or other question keeps its original options. Subsequent saves record the new version. Historical frames keep their original timing.

The private [resolution](engine/restore/obligations.ts) records one decision and its causes. `choice` identifies the decision. `selection` supplies the facts needed to answer it. `active` runs from the outermost unresolved ability to the innermost game transaction. Each entry identifies a print or shared mechanic, with its typed progress and any controller and source attribution. For simultaneous triggers the game saves which abilities matched, the subset offered and their order. A cold read validates these facts and builds the prompt without advancing play, rerunning Smart timing, matching new triggers or consuming randomness.

An interruption belongs to the instruction that opened its reaction window. Damage produces individual trash events for the cards lost from grip. The window still records damage, so those events cannot be mistaken for an unpaid trash cost. Likewise, an install can trigger a mandatory removal, and that removal owns any memory check. A printed rez discount can wait for a forfeit and its reactions before it quotes the final price.

Installation references span the turn, run and active rules. A declaration and a card snapshot that refer to the same installation share one set of marks, whichever is saved first. If the card has since moved, the current copy has separate marks. The [recovery fuzzer](fuzz.ts) checks the complete private position after resaving a restored match, then compares the next answer and exported playback with uninterrupted play.

### Konjin and sealed bids

Here is the resolution and part of the root from the [Konjin test](tests/server/continuations.test.ts), after materializing the Corp’s bid of 1.

```json
{
  "root": { "currentAction": { "kind": "run" } },
  "resolution": {
    "choice": { "choose": "bid", "contest": "psi" },
    "selection": { "corp": 1 },
    "active": [
      { "mechanic": "encounter",
        "progress": { "event": "encounter", "first": true, "passing": { "$server": "hq" } } },
      { "mechanic": "trigger",
        "progress": { "event": "encounter", "ordered": false },
        "control": { "side": "corp", "source": { "$source": "SBo6No1FLNcIq1" } } }
    ]
  }
}
```

Only the Corp has committed, so the Runner bids next. The move records `credits: 1` for authorized playback. The open contest separately records `corp: 1` in its private state. Both values are plain numbers. Reading the delta never requires interpreting the move. Across the seven frozen bid rows, ordinary numbers also compressed slightly better than cross-references. The Runner’s view keeps that commitment private. Zero is a committed bid. An absent Corp bid means the Corp is still choosing.

Once both sides commit, the [psi contest](engine/cards/shared/events.ts) owns the amounts and identifies the payer. A funding choice means that player still owes the bid. A payment reaction means the credits have already left their accounts. Split funding stores only the assignments and remaining sources. Both psi and trace derive the amount, side and purpose from the enclosing contest. A nested contest owns its own bids, so closing it requires no transfer back to its parent.

### A nested installation

This is the complete resolution in the [Humanoid Resources test](tests/server/printedRules.test.ts) when A Teia offers another install.

```json
{
  "choice": { "choose": "install-in-other-remote", "card": "a_teia_ip_recovery" },
  "selection": { "subject": { "$piece": "RfmkuPTuDrilYD" }, "server": "new" },
  "active": [
    { "card": "humanoid_resources",
      "progress": { "installations": 1, "subject": { "$piece": "cYqvJZNl9ArWhl" } } },
    { "mechanic": "trigger", "progress": { "event": "install", "ordered": false },
      "control": { "side": "corp", "source": { "card": { "$piece": "RfmkuPTuDrilYD" } } } }
  ]
}
```

The direct install succeeded before its reactions began. A Teia owns any extra install. Once that reaction settles, the [Humanoid Resources rule](engine/cards/elevation/asset.ts) checks its own count and offers the second install. Declining ends the installs. The rule then offers an operation. Those future choices come from the installed card text and implementation. The position contains no list of later operations, return addresses, menus or suspended iterators.

The [engine](engine/effects.ts) executes these rules synchronously until the next decision or terminal result. When a child completes, the innermost active domain rule uses its own progress to settle. Any new interruption must resolve first. Shared mutable values use local ownership links only when more than one record needs the same value. If an encounter and a lingering effect refer to the same installation after the ice is trashed, they still share that retired installation. A later install of that card has a new identity. The checked-in [contracts](engine/restore/progressContracts.json) describe the allowed data shapes. They contain no executable rules.

The database payload and portable download each use version 3. The private engine image has a separate schema. The [match version](version.ts) uses a schema 4 prefix and a build ID. These numbers evolve independently.

### An update while someone is choosing

Rust restores the recorded decision and builds the menu with the installed rules. A [signed choice](rust/server/src/native/matches/board/keys.rs) binds the match, branch, head, seat, decision and individual offer. The server checks it against the current legal choices. A changed offer can invalidate a button without advancing the board. A successful save check establishes that the decision can be resumed. It does not compare the rendered menus.

The TypeScript reference reader uses a separate offer fingerprint. Its update procedure and saved pool examples follow.

1. Restore the target state, including active abilities and the exact decision boundary. A missing rule, invalid reference or incompatible engine schema blocks live recovery. The server leaves the recording intact.
2. Open the [pending prompt](engine/effects.ts) and compare the offer with its stored 128-bit fingerprint. The [fingerprint](server/boardStorage.ts) sorts alternatives by private rule identity and quoted terms. It includes the actor, targets, prices, funding and bid limits. Wording, previews, grouping, language and the order of buttons have no effect on it. Lists recording answers keep the player's chosen order. A mismatch on the same build stops recovery.
3. If the offer changed across builds on a verified position, issue fresh keys. Reject stale clicks, including bundled selections. Refreshing a prompt takes back zero moves and adds no artificial step. Each position keeps its original build ID because an off-turn setting or rewind can update the match version without replacing the position.

The server binds each live choice to the match, branch and decision. Only explicit public card naming includes the design ID alongside the signed token. Copy identities stay on the server. The server checks current eligibility and terms again when consuming a token, including each item in a plan. Migration 24 creates the database secret used to sign choices. Keep this table in normal database backups. Recordings contain no signing secret. Positions from before this change keep their checksums and receive new keys when opened for play. The [match pool](engine/cardPool.ts) applies when reopening an ancestor or continuing a branch. If both the position and the match lack a pin, the reader uses pool 1 and the saved public format. Pool 1 preserves the 613 designs available before versioning.

### Pinned rules and public formats

Rust keeps the pool version and both public deck formats in the saved game. It uses the [room or solo pool](rust/catalog/src/pool.rs) for legal card names and subtypes. Preserve both formats and the original pool on a rewind. The installed rules resolve future choices.

In the TypeScript reference engine, the [pool version](engine/poolVersion.ts) and the public format answer different questions. The version selects the card pool and versioned rule behavior for a saved game. The format selects the public restrictions within that catalog. Preserve both when reopening, rewinding or branching. Keep the [ordered historical membership data](engine/cardPool2026.json) stable across workshop changes.

- Pool 5 expanded the ice subtype menu. Earlier pools preserve the original eleven options for Pelangi, search order, linked deposit and interest triggers, and their rules for exchanges, payouts and copied ice.
- Pool 6 added declarations by public format, including identities and all ten card types. It supports skipping repeated questions, choosing a count of identical rewards and distinguishing delayed effects of repeated plays.
- Pool 7 distinguishes delayed activations from the same source even after that source leaves play. It also changed install timing, advancement transfers and the order of costs and targets for some cards. Restore an older interrupted choice under its original rules.
- Pool 8 supports [Reboot](REBOOT.md). The [public menu](engine/cardPool.ts) uses the selected edition when both sides share it. A mixed solo game involving Reboot uses the union of the selected Reboot edition and Unlimited. If both decks use Reboot but their editions differ, use the Corp’s edition in that union. Mixing a historical edition with a different format when neither is Reboot uses Unlimited. Legacy format IDs keep their saved membership and ordering. Never derive a naming menu or a hidden defense window from a private decklist.
- Pool 9 keeps pool 8's card membership. It corrects the quoted and payable icebreaker surcharges, including restricted credits and counter costs. Historical positions and puzzle playback use the original signed prices until a live or recorded timing upgrade. A payment that also trashes an installed card keeps that choice until both costs are paid.
- Pool 10 keeps the same cards. Once the Runner chooses from an Archives order with Quick picks, the last public card can still offer Access, Steal, Host or Remove. Earlier recordings and puzzle solutions retain their original decision sequence.

Timing version 11 separates these rule fixes from pool membership. Resuming a live match or branching from a rewind refreshes an ordinary, uncommitted version 10 action or paid-ability menu. If its legal choices or quoted prices change, the server reissues the keys and rejects the stale offer. A pending payment, queued action or older timing format instead upgrades at a safe boundary. A paid activation or selected install finishes under its existing terms. The original position, replay and public naming pool remain unchanged.

Timing version 12 uses the same upgrade boundaries for versions 10 and 11. Glenn Station distinguishes storing a card from HQ from retrieving one, even with a public condition on the agenda. A purge preview includes active conditions that react to the purge. Facedown storage leaves an event or operation inactive. When a storage ability holds an unplayed condition card faceup, the engine marks that copy as stored until it moves. Earlier positions without that distinction keep their recorded faceup conditions.

The upgrade applies the corrected break fees even in older pools. It corrects the paid window after an operation, reapplies the Corp's remote limit when a Runner current stops blanking the identity, requires a removable tag for a rez payment and checks gained subtypes when choosing a host.

Puzzle solution playback uses its [own pool and timing pins](PUZZLES.md#exporting-and-adding-puzzles). Solver attempts start under the current rules.

### Keeping a selection through an update

The two-group effect editor keeps unfinished edits local. Its optional `reverse-groups/` move prefix and `reverseGroups` flag exchange the labels on a signed split. Psychomagnetic Pulse stores the resulting A mask in the Runner decision. Puzzle lines use the original explicit offers.

An open tab reconnects and requests the board again. It [keeps the existing view](ui/seatBoards.ts) when the same decision looks identical, so a chat message or vote preserves a selection. Changed choices and card visibility take effect even at the same revision. If the server replaces the choices, the player starts any unfinished selection again. The **Refresh** button loads new browser code and reopens the saved match. Tabs running older code can retain expired buttons until the player refreshes.

Future play uses the installed rules. Changing Smart timing affects future stops. Rewording prompts, moving helpers and changing how Konjin starts its encounter leave the pending bid intact. A fix to the calculation that runs after the bid takes effect when the player answers. Already paid costs and earlier logged results stay as recorded.

[Pack assembly](registry.ts) installs a [shared rule index](engine/ruleIndex.ts) after all cards and Heist systems are registered. Encounters, saved references and progress validation use the same printed and named arrows. Importing a storage module before the game cannot capture an empty catalog. Trying to use an uninstalled index fails immediately.

For example, [Týr’s second arrow](engine/cards/ashes/ice.ts) can stop while trashing a program. The printed arrow supplies the mandatory choice and its targeting restrictions. The position identifies the choice without repeating mutable flags for optionality and card type. Its printed rule awards the credits after the trash settles. The enclosing subroutine requires exactly one matching Týr ability at that point. A missing or duplicated ability would change the payout even with identical prompts. A copied arrow retains its printed identity and the actual firing instance.

Every registered resolution checks its [direct interruption](engine/interruption.ts). The [codec](engine/restore/obligations.ts) checks each relationship from the inside out and stores a fact only once when the child determines it. [Printed rules](engine/cards/shared/printed.ts) check the controller, source and commitments. Complete saves also require an enclosing action or turn. The writer, live reader and save preflight all enforce these requirements. An isolated test can exercise a rule without a whole turn.

A divided [payment](engine/payments.ts) saves each allocation, including zero, and an ordered list of remaining sources starting with the one on offer. Each physical copy has its own identifier. Reordering the installed cards cannot change which Mantle pays. Reopening recomputes eligibility and balances, checks fixed precedence and rejects a repeated, missing or ineligible source. The kind of cost determines the applicable terms. The debit uses the controller of the enclosing effect. A Runner who activates Self-modifying Code during a run therefore cannot trigger GameNET by paying for that ability. Damage prevention likewise keeps its offered order.

A helper refactor can split or inline a function without changing the position. Changing what a saved quantity means, removing an ability or reassigning a printed arrow requires a compatible reader or migration for the affected positions. Check each playable rewind ancestor as well as the head. An invalid position blocks recovery even if its prompt would still look correct.

### Checking an update

For a current local database run `npm run check:saves` from `game/` with `DATABASE_URL` pointing at the private restore. The [Rust checker](rust/README.md#checking-native-saves) authenticates playable heads and eligible rewind targets under the candidate build. Require zero blocked games.

For a [managed restore](deploy/README.md#native-database-recovery), run `trace7-server --check-saves` and `trace7-server --check-archives` against the same copy as the restricted runtime role. The [archive check](rust/server/src/native/recordings/verify.rs) requires `PUBLIC_ORIGIN` and `GAME_MULTI_ACTIVE=1`. It verifies signatures, retained branches and report markers. Require both checks to pass and reconcile archive counts with the backup. After retirement the checker cannot compare the recordings to the original tables.

For a historical v3 reference database only, point `DATABASE_URL` at an isolated copy and run `./postgres run node --experimental-strip-types server/checkSaves.ts` from the matching game directory. The [preflight](server/checkSaves.ts) reads small batches in read-only transactions, checks the live head and each eligible rewind ancestor, including those of finished games still eligible to reopen, and reports counts of unchanged, refreshed and blocked games. Exit 1 means at least one game is blocked. Exit 2 means the check could not run. This is an explicit check, separate from server startup.

Run `CHECK_CONTINUATIONS=1 BOT=hard MANUAL=1 ./with-bun bun --no-env-file fuzz.ts 20 301` to restore through the TypeScript reference codec at every decision and compare with uninterrupted play. The same check writes the actual play at each revision, including the terminal move. It exports and reopens the recorded board deltas, then compares every move and board against uninterrupted play. Seeds rotate through Corp, Runner and omniscient views. Omit `BOT` and `MANUAL` for randomized choices and automatic payments.

To compare outcomes through subsequent decisions, set `REFERENCE_GAME` to a trusted prior v3 game directory and run `./with-bun node --experimental-strip-types fuzz.ts 200 1`. The [sampler](fuzz.ts) compares private positions and visible outcomes in both engines after each answer. By default it checks archive recovery every twentieth game. Set `CHECK_CONTINUATIONS=1` to check every game. Review intentional differences and exercise both sides of a changed rule in a focused test.

### Compatibility fixtures

These fixtures test TypeScript compatibility. The [legacy flag reader](engine/legacyFlags.ts) converts card-named state on load, including pending runs and shared installation marks. A spent allowance or prevented damage can have a value of zero. The [recovery tests](tests/server/legacyFlags.test.ts) check that limits, bonuses and expiry survive reopening. The frozen Şifr comparison projects the actual hand-size penalty back onto the identity where the older reader observed it. The input bytes and expected checksums are unchanged.

CI opens [frozen synthetic saves](tests/recovery/positions.br) using the candidate reader and compares subsequent play with [reviewed outcomes](tests/recovery/cases.json). The [coverage inventory](tests/recovery/coverage.json) records the strongest evidence for each decision, printed ability and persistable mechanic. The [test](tests/server/frozenPositions.test.ts) rejects unreviewed coverage changes. Isolated AI analysis cannot enter a save.

Ice encountered from HQ or R&D gets a temporary public handle and face. The original card stays in its pile. Break plans target the current encounter. The board, receipts and replay use that same public handle. [Puzzle scripts](puzzles/locations.ts) address the active ice by its design and the portable slot `encounter.1`. An opponent reply records the design and occurrence without a physical copy or installed position.

In the pre-release Archangel example (input 772, zero-based), concealing the original copy ID in the trace first changed two successor checksums. Giving the whole encounter a temporary handle changed all five checksums on the Yes branch. Restoring only the previous run and trace IDs in the comparison reproduced the previous checksums. The encoded inputs, private answers, No branch and coverage are unchanged. The [encounter regressions](tests/engine/historicalIce.test.ts) check the bid, payment, selective breaks and both seats across a restart.

The live piece has one orientation. The save format still carries two booleans for older readers. If both are true, recovery starts the card rezzed, so it turns facedown on derez. The Runner’s memory belongs to the installation and appears only on that seat’s hidden server cards as `seenId`. Each replay step uses the information recorded at that step. Older recordings without this field have no Seen badge.

The match log's extra access line changes one Warehouse successor (input 163, zero-based). It pushes a run event out of the 18-line window. Reinserting that event in each view reproduced the old answer checksum. The input positions, coverage and the four release 183 game checksums are unchanged.

The Archives reveal caption displaced a trash event at Warehouse input 18. The [frozen comparison](tests/recovery/continuation.mjs) keeps that event in the historical window and omits the newer public deck-peek counts. The [release 183 check](tests/server/priorOutcomes.test.ts) compares the complete restored board first, then reconstructs the original captions and event positions for its digest. All 1,839 frozen examples and four release 183 games still match their original checksums.

In the original 580-position sample, orientation and Seen changes affected 330 examples. Of those, 318 stored both booleans on at least one piece. Reinstating the old flags on those pieces and omitting the new memory mark reproduced the previous checksums. Only the expected checksums changed. The input positions and coverage remain intact.

| Level | What the test exercises |
| --- | --- |
| History | Every recorded prefix of an opening and its deltas. Scenarios cover Konjin, Winchester, Humanoid Resources, Týr, Tributary, Self-modifying Code and Warehouse. |
| Match | A complete prepared position. Each fork uses `Match.apply`, writes the successor delta, reopens it and continues to another action or the result. |
| Isolated | A decision and its direct answers without requiring a whole turn. |
| Settlement | How a rule finishes after a child returns. This alone establishes neither a playable interruption nor that the rule can only run synchronously. |

The [installation check](tests/recovery/installation.mjs) starts separate processes with the engine, recording reader and position codecs imported first. They round-trip every subroutine. One process saves a compound Týr arrow after an extra gain. Another installs a different condition and payout, answers both possible targets in separate forks and reopens each successor. Neither branch applies the changed opening gain.

The suite also tries dropping or duplicating owners and replacing a child with an impossible decision. Add an opening history or a prepared match whenever a new interruption becomes reachable. Preserve the distinction between real play and a unit probe.

Keep the original inputs when correcting an unresolved effect. Review the specific outcome changes separately from changes to the serialized examples. Use Node 22.15 or newer and run `node --experimental-strip-types tests/recovery/freeze.mjs` from `game/` to generate synthetic candidates in a new temporary directory. Preserve prior samples as the catalog grows. For an intentional rules change, compare the relevant case and its source scenario before updating its expected answer. The [CI review pins](tests/checkEffects.mjs) for samples, coverage, expectations and historical IDs are independent of the recorder. The first baseline uses the v3 release candidate. Future readers have to open those bytes even if their own writer changes. No earlier v3 draft shipped.

[Historical print IDs](tests/server/printIds.json) stay reserved. Add new prints to this list. When merging designs or retiring a card, register its old ID in the [catalog](catalog.ts) with a surviving display ID or its own display metadata. Historical entries retain the recorded ID for imports, board references and captions. They cannot enter a deck or live position. Migrate still-playable games before removing a rule they require.

### Adding rule state

For Rust, preserve the [typed checkpoint and event journal](rust/README.md#native-checkpoint-format), check [who may see the position](rust/README.md#who-may-see-a-position) and exercise the next choice after a cold restore. Compare the resulting state and each authorized perspective with uninterrupted play.

Use this checklist for the TypeScript reference engine.

- Keep lasting game data on the match or a component it owns. Use ordinary rule values and registered types. The codec preserves shared references, including a particular installation’s marks and nested effect scopes.
- Use `ask` to register an offer builder and its answer together. Use [`domainQuestion`](engine/effects.ts) for a rule that builds a complete decision. Its answer receives the selected `Option`. Resolve the effect by that option’s value, mode or copy. If a handler needs the full menu, read the option from the supplied decision and index. Never use the index to select from a separately built list. Reopening must be safe even after changing the wording or Smart timing policy. Keep prompts, legal menus, localized messages and callbacks out of the saved facts. The [codec](engine/restore/engineState.ts) rejects presentation fields and unregistered functions.
- Delegate a final action with `return yield* action`. For an active ability, define its typed game progress and settle it with `cardRule` or a shared `mechanic`. See [active card abilities](engine/cards/README.md#active-card-abilities). [CI](tests/checkProgressSchema.mjs) compares all registered schemas against the checked-in contract. [Rule checks](tests/checkEffects.mjs) guard decision boundaries and compare subsequent play after a cold restore.
- Give each answer a stable [semantic identity](engine/choices.ts) for offer checks across builds. Validate grouped picks and turn order against one [live menu](engine/match.ts) and preserve submitted order. Discard signatures when the offer changes. Check that reordering a menu preserves the result and a stale or duplicate pick cannot partially apply a plan. Retain only the choices needed by subsequent effects. When adding a field derived from the board, decide what historical fact and visibility the replay must preserve.
- Exercise the new effect across a save and restore while a choice, reaction or payment is pending. Compare the result of the next answer with uninterrupted play. See the [card audit](CARD_AUDIT.md#choices-held-across-prompts), [history checks](tests/server/playback.test.ts) and [visibility tests](tests/engine/observables.test.ts). The [frozen positions](tests/server/frozenPositions.test.ts) check that prior saves still open and resolve correctly.

## Retention

The [native server](rust/server/src/native/matches/timeline.rs) sets `openExpiresAt` on the deal and renews it on each move or applied rewind. Both players share one deadline. Viewing, chat and rewind proposals leave it unchanged. A day is 24 hours.

| Unfinished game | Time since the last move |
| --- | --- |
| Learn to play, campaign including practice, official and community puzzles | 7 days |
| Skirmish, multiplayer and Heist | 30 days |

Finishing clears the open deadline and sets `replayExpiresAt` 90 days ahead. The [server](rust/server/src/native/matches/retention.rs) caps `reopenExpiresAt` at the final move’s `lastActiveAt` plus **30 minutes**. The [existing restrictions](#sharing-and-rewind) can close rewind sooner. Both the proposal and its approval must be made before the deadline. Chat, votes and viewing leave it unchanged. Expired requests stop blocking sharing and rematches immediately. Reopening clears both deadlines and starts a new open period. Finishing again starts both clocks afresh. Undated legacy finishes are closed to rewind.

After this window, a finished puzzle remains available for review. Restarting it creates a fresh attempt under the usual quota and invitation checks. The saved solution line, earlier solve and recording survive.

The [Rust retention worker](rust/server/src/native/matches/retention.rs) sweeps at startup and daily, checking for newly closed rewind windows about once a minute in between. To finalize a result it authenticates the completed branch and computes totals before locking the match. It skips a locked or changed row. Finalization sets `playbackOnly`, clears pending timing and free rewind, and keeps the signed frames. The deadline closes rewind even when the worker has yet to finalize the row.

Earlier TypeScript deployments used a [compaction worker](server/compactionWorker.ts) to rewrite v3 positions and remove recovery data. A rollback cannot restore discarded state.

Guest games also have a 30-day `guestExpiresAt` deadline, renewed by the deal, moves and applied rewinds. The earlier deadline controls access to the board. Guest expiry removes the result, personal credit and linked guest receipts. Public puzzle totals remain. Registration on the same site and browser claims unexpired guest games and any remaining puzzle solve credit in the account transaction. Signup removes the guest deadline and preserves the open or replay deadline.

Older saves may have only a start date. The first [cleanup pass](rust/server/src/native/matches/retention.rs) that locks an eligible undated game gives it the full 7 or 30 days from that pass, or 90 days for an undated finished recording. Later sweeps leave that deadline alone. An existing guest deadline can still arrive sooner. Games predating guest retention get no retroactive guest deadline.

At open, guest or replay expiry the server closes access to the board, log, replay, rewind and watch links. Expired open games disappear from resumable lists without awarding a win or loss. If someone solved a puzzle and then stepped back, the [library](puzzles/progress.ts) keeps the solve even after the reopened attempt expires. The next play starts a fresh attempt. Guest solve credit lasts only until guest expiry unless claimed at signup.

The newest Heist raid marks the current attempt. When an open raid expires, the lobby treats that attempt as abandoned. This prevents an earlier completed raid from becoming current again. The expired raid gives no result or reward. A new attempt can reuse its number with a fresh deal. Finished raids retain their results, and a completed preparation that has yet to advance keeps its seed even after replay expiry.

At open or replay expiry, the native sweep deletes `native_steps` for **all branches**, clears private match details and removes a room only if it still points to that match. Registered players retain a history summary. An expired unfinished game has no winner. At guest expiry the worker removes the native game and its linked guest receipts. A later pass can retry a locked record. Physical deletion may lag the deadline.

[Historical archives](rust/server/src/native/matches/legacy.rs) enforce access deadlines when read. Signed archive bytes, private backups and previously downloaded files can outlive access to a recording.

For a registered player, a finished match keeps its seats, identities, start date, mode, winner, reason, turn, score, cosmetics and progression metadata, including lesson and puzzle completion. Expired results with saved totals open a summary in Match history. Viewing a saved scorecard requires seat access. Discarded recordings cannot supply missing totals. Agenda flags, credit timelines and the board expire with the recording.

## Match limits and history

On public servers, each player has 2,000 recording slots, including up to 16 unfinished matches. Each multiplayer game counts once for each participant. Solo games, puzzles and lessons also use slots. Expired games and recordings stop counting at their deadlines, even before cleanup. Reopening a finished match uses its existing recording slot and requires room under the unfinished-match limit for each player.

If either player has used all 2,000 slots, a new game must wait for a recording to expire. The server checks that limit first because a concession still leaves a recording.

The [Close games dialog](ui/CloseGames.tsx) fetches the player's current open games, including puzzles. It preselects only solo games. After review and confirmation, it sends a separate concession for each selected board with the revision and branch the player reviewed. A move on that branch can advance the match while the player confirms. A rewind, expiry or result blocks the concession for that game alone. The dialog reports acknowledged concessions and reloads the list after a partial failure. It leaves new games unchecked and requires fresh confirmation before retrying. An interrupted request may already have committed.

Match history shows 30 results per page, newest start first, with the match ID breaking ties. Search and status counts apply across the entire history. Unfinished games move to **Expired** at their deadline, before cleanup. This includes expired puzzle attempts. Playable and completed puzzles stay in the puzzle library. Finished games remain under **Finished** when their replays expire. Signing in loads recent games, open tables, rematch offers and the results needed for progression. Reopening a match refreshes progress, and a campaign briefing can look up an earlier story run separately.

The [Rust history reader](rust/server/src/native/matches/store.rs) combines the owner’s native summaries with eligible [historical results](rust/server/src/native/matches/legacy.rs). The native game takes precedence for a shared ID. Search and sorting run on the server across that player’s summaries, so cost can still grow with lifetime history. The browser receives only the requested page.

[Replay descriptions](engine/playbackMove.ts) use the visible source, action kind and mode. For example, the same `tag` mode can give, take or remove a tag. The [card descriptions](engine/cards/modeLabels.ts) and [Heist descriptions](heist/playback.ts) contain presentation data only. Retain the labels for historical prints when retiring their executable rules. A server slot normally identifies a hidden card. When the acting seat sees its print during access, the move can name the card without retaining its physical handle. Other seats still receive a private decision. For Business As Usual, the visible counters at the time of the choice distinguish a selection with no eligible target.

## Portable file format

Choose **Export replay** beside a finished game in Match history, or **Moves → Export replay** during playback. Select the view you want to keep. Each file contains one authorized perspective along the current branch. **Both** includes both hands and deck order. Anyone with a file can see everything it contains.

**Match history → Open replay file** opens a file locally with the same board, sounds, controls and log. The recording stays in memory while open. It is never uploaded, added to account history or executed as engine inputs. Flip a Both recording to see the table from the opposite seat. A one-seat file cannot reveal the other seat’s private view. Files are editable and cannot prove a match result.

The [v3 format](protocol.ts) pairs each play with its visible result. The header stores `formatVersion`, `version`, `perspective`, `branch` and optional `cardBacks` and `cardAnimations` once. Each entry in `steps` contains `move`, `board` and an optional `recordedAt`. The optional `reportedMove` cursor locates a reported step in admin playback.

The server stores `recordedAt` in the checksummed position at append time, in Unix milliseconds rounded down to the second. It stays outside the engine and follows the original step through reconnects, rewinds, log pages and replay exports. The log shows the same time for captions produced by one move. Timing preferences and opponent decisions with no visible board change have no timestamp in playback. Missing times stay unknown, including in older files and matches started before recording began.

- The first move is `opening` with a complete board. After that, [moves](engine/playbackMove.ts) describe the selected play using the actor, card references, targets, quantities, modes, prices or subroutine indexes that apply. A quoted cost can differ from what actually happened. The recorded outcome is authoritative. Opposing decisions carry only the actor and `private`. The viewer can still describe public consequences from visible events.
- When the Corp selects a host as the install destination, the move records a visible card reference in `host` and leaves `server` absent. Older readers can omit the optional host and still describe the install. As with a server install, the Runner receives a private Corp decision.
- [Projection](engine/playback.ts) omits prompts, offered actions, selections, shortcuts and timing controls. Pure preference changes take no step. A report or old bookmark pointing at one opens on the preceding board. Actual passes and responses still count. [The private writer](server/matchStore.ts) records one move alongside the existing outcomes, without duplicating boards or making a separate recording per viewer. Changes to the Smart policy or menu wording never require re-simulation.
- [Board changes](engine/playbackDelta.ts) apply only to the previous board on this branch and perspective. Omission means unchanged, `null` clears an optional field, and player fields update independently. Changed piles replace their arrays. `serverChanges` updates fields at existing server indexes. A topology change replaces `servers`. `logDrop` retires the oldest lines before appending `logMessages`. With `eventDrop`, the same rule applies to `events`. Without it, a supplied event array replaces the window. The reader reconstructs each position once on load for direct seeking.
- Readers ignore unfamiliar top-level board fields in openings, patches and stored positions. The server verifies the complete position and its audience masks before filtering. It retains the original facts for the next delta. Exports explicitly select board fields. The file importer also removes unfamiliar nested fields before re-export. Known controls, invalid patch operations and malformed required fields still fail import. A new operation or a change to the meaning of an existing field needs format coordination.
- Plain and gzip downloads share the same format. Both encoded JSON and the sum of reconstructed compact boards are limited to 32 MiB. The reader validates the move schema, perspective, patch bounds and imported positions. CI checks every projected action exercised by the rules suite, compares all three perspectives to the private recordings, checks that new positions have no stored menus or input keys, and verifies both file sizes and exact board reconstruction.
- Older browsers can still request v2 snapshots or omit the version for v1. Imported v1, v2 and unversioned files export as v3. They lack authoritative input identities, so a historical caption can survive as a scoped `legacy` move. The importer preserves ambiguous steps. New moves generate localized captions from facts at playback.
- `version` identifies the recovery schema and build at the match head. A different build does not prevent playback.
- [The file reader](ui/table/importReplay.ts) accepts older exports without `formatVersion` when they match the original layout. It checks the uncompressed size and board structure before playback. Unsupported format versions, missing catalog cards and invalid board positions are rejected. Re-exporting an imported file produces validated JSON and omits unknown fields. For a future breaking change, increment the format version, add a reader that maps previous versions to the new display model, and keep a round-trip test for the previous layout.

### Older downloads and browser clients

The [legacy reader](engine/promoteReplay.ts) fills missing messages from each perspective’s own text. Unknown wording survives once as an explicit `@legacy` message and may still appear in English. The compact reader rejects competing captions and checks the shape of message arguments before interpolation. Reading a saved position or importing an old file makes no persistent changes.

The reader also recognizes [historical game phrases](engine/replayPhraseMap.ts) in previously promoted recordings. It uses the action or log entry where the words appeared. For example, it can translate an old breaker price written as “2 cr” while preserving that spelling in English. For a downloaded tape with a grouped decision, the reader uses only options visible to the acting player in the preceding recorded position. In a both-seats replay, the move identifies the acting player even when the board faces the other side. An abbreviated or ambiguous choice keeps its original wording. The browser upgrades marked historical v3 captions once when importing a file. Current server playback needs no phrase recognition. Literal arguments are never reparsed. Re-export as JSON to keep the upgraded messages in the file. For a compressed server response, browsers with gzip support regenerate the download from the same validated tape as JSON.

A card message normally carries the disclosed English title. Current and former Heist system titles also carry the public catalog design and, where applicable, the face. The reader checks the title against the design and face, accepting [former system names](heist/physical.ts) only for the corresponding printings. Playback shows the current name and preserves the recorded caption for checksums and export. Writers reject additional fields such as copy handles. Readers discard unfamiliar metadata. Older title-only messages remain readable, though a missing design can be ambiguous. Readers from before the rename may reject recordings with the new titles.

An installed card with a visible identity and strength may include `strengthSources`. Each entry pairs a signed amount with a translatable label. The engine includes only the card’s own and publicly attributable modifiers. The recorded strength is authoritative. Older boards without the breakdown can still show the printed strength and the unexplained difference. Live Undo help uses the actor of the latest decision, already visible in history, without the opponent’s input or timing settings.

When the server exports a selection or a trigger order, it preserves the whole recorded choice for viewers allowed to see it. The first action alone does not describe the move.

### Evolving replay records

An addition can stay in v3 when an older reader can safely omit it. The producer must supply everything that reader needs to display the same play with the same visibility. For example, a card slot retains the English title while identifying one of several public designs.

```diff
- {"key":"@card","args":{"0":"Afterimage"}}
+ {"key":"@card","args":{"0":"Afterimage","id":"heist_upgrade_afterimage"}}
- {"key":"{0} credits","args":{"0":"21"}}
+ {"key":"{0} credits","args":{"0":21}}
```

- Write only declared fields. New [board fields](engine/playbackDelta.ts) must be classified as visible data or live controls. Use the same [nested board schema](engine/replayBoard.ts) for stored and imported views.
- Preserve the original move, caption and reconstructed state for checksums and child deltas. Filter a separate projection before returning a seat view or re-exporting a download. Ignore unfamiliar fields on records, including nested messages, card references and moves. Keep untrusted input size and depth limits.
- Validate known fields, exact template slots, audience masks and the selected move variant. A private move with a card, a hidden target with an ID or a conflicting caption is invalid. Additions that change how a reader must interpret existing data, visibility, choice identity, executable state or patch operations need an explicit reader and a version boundary. An old reader cannot infer those semantics from a new field name.
- Test both directions. Open earlier bytes, then inject future fields and confirm that the original checksum and next delta still verify and no extra data reaches either download format.

## Upgrading stored recordings

A fresh schema 30 database needs no conversion. For older backups, keep the original intact and work on an isolated restore. The procedures below prepare historical TypeScript recordings for the next stage. They cannot produce a current playable database on their own.

For populated original tables, use the [schema 28 tools](rust/README.md#upgrading-an-existing-database) to convert active games, archive the originals and compare the results with their sources. Resolve every missing playable copy and verify the retained forks. Rehearse recovery from an independent encrypted backup before [retiring the original tables](deploy/README.md#native-database-recovery). A digest alone cannot establish recoverability.

For a database with pre-v3 positions, use the [release 183 tools](https://github.com/PenguinToast/trace-seven/tree/1dba96b2ae6daffa53cbcc8588ea16f456c49f4f/game/server) on that copy. Keep that image or its source available for as long as those backups exist. Downloaded replay files use the [browser importer](#older-downloads-and-browser-clients) and need no database migration.

1. Keep an untouched backup. Use the release 183 image with its original build and release number. Point `DATABASE_URL` at the restored database, with no serving replicas attached. The converter requires PostgreSQL schema migration 10. For live saves predating match schema 4, use their corresponding historical upgrade tools first.
2. From the release 183 game directory, run `bun --no-env-file --no-install server/checkSaves.ts` and `bun --no-env-file --no-install server/backfillPlayback.ts --dry-run`. Resolve any blocked or invalid games. Review any playback-only positions, which can still be viewed but cannot become a live rewind target.
3. Run `bun --no-env-file --no-install server/backfillPlayback.ts --apply` on that copy. Each match commits separately, including retained report branches. An interrupted conversion can be rerun. Pruned positions stay empty.
4. Repeat the release 183 dry run and require zero `needsBackfill`, `busy` and `invalid`. Run the [historical save preflight](#checking-an-update) with the matching TypeScript build. Resolve blocked games before proceeding to [message migration](#migrating-v3-messages).

### Migrating v3 messages

Production and the development database completed this conversion on December 8, 2026. A second scan found no pending changes or blockers. The converted TypeScript database uses structured captions on queued actions and rewind proposals, and structured entries in every recorded log. The browser still handles earlier downloads. See the [verification results](CHECKS-archive.md#completed-message-migration--december-8-2026).

For a backup that predates the conversion, use the [release 197 converter](https://github.com/PenguinToast/trace-seven/blob/44aefa2ecf4d0253bcf3e6ee4476621378c5bca8/game/server/migrateMessages.ts) from that build on an isolated restored copy. Finish any pre-v3 conversion first. Keep the original backup untouched.

1. Point release 197's `DATABASE_URL` at the copy. Run `bun --no-env-file --no-install server/migrateMessages.ts --dry-run` and `bun --no-env-file --no-install server/checkSaves.ts`.
2. Resolve pending proposals, ambiguous designs, missing move facts or failed checksums before proceeding. The converter reports blocked match IDs without disclosing captions or hands. It preserves each perspective, private engine state, recorded offers and the original English.
3. Run `bun --no-env-file --no-install server/migrateMessages.ts --apply`. Each match commits separately under a lock. The converter verifies rewritten positions, preserves pinned branches and updates rewind labels without reconstructing pruned frames. Rerunning after interruption is safe.
4. Repeat the preview and require zero changes, stale matches and blockers. Run the [historical save preflight](#checking-an-update) with the matching TypeScript build. Require zero blocked saves before the [schema 28 conversion](#upgrading-stored-recordings).

### Rollback

A database that has reached schema 29 requires a [compatible Rust build](deploy/README.md#native-database-recovery). Keep the verified pre-upgrade backup. Restoring an earlier snapshot requires reconciliation of every intervening write.

For historical TypeScript databases, the message migration requires release 197 or later. The rollback build must also support the designs and rules in each saved card pool. Release 268 cannot resume games that use the new historical or Reboot designs. Release 183 is for [offline conversion](#upgrading-stored-recordings) only.

The TypeScript reference server checks the saved position and pending rules in either direction across releases. Release numbers order deployments. A compatible rollback may advance the match using its installed rules, including any older behavior for unresolved effects. During overlap, either replica can handle a move. Run the [save preflight](#checking-an-update) on the target build and drain the outgoing build promptly when changing rules.

Builds preceding the shared-title card messages can reject new positions and downloads that contain these slots. Refresh older browsers and use a build that accepts these slots for rollback after they have been written. The v3 format number alone does not establish compatibility.

### Production conversion scope · December 7, 2026

Release 183 converted all 22,547 retained positions across 322 games after a successful test restore. The 751 already pruned rows stayed empty. The combined size of frames, input keys and indexed captions fell from 77,647,940 to 19,381,384 bytes. This measures payloads only. PostgreSQL can reuse freed space after vacuum.

All 87 live games and 216 finished games with eligible rewinds passed preflight. The remaining 19 games had no available rewind. The rehearsal checked 20,398 eligible ancestors. After conversion 141 of the 303 playable branches would issue fresh choice keys at one or more positions. No game was blocked or reduced to playback only. A second full scan found no remaining conversions or invalid positions. Once 184 became the rollback build, we removed `rulesRelease` from all 322 match headers without rewriting recorded positions.

## Compression

Each original TypeScript v3 storage payload has a three-byte prefix (`T7` and version 3) and a level-6 DEFLATE stream. Each change identifies its base revision, which must match the row’s parent. Only the opening omits this field.

The [native server](rust/README.md#native-checkpoint-format) saves authenticated game state, choices and disclosure facts in `native_steps`. It derives boards from the state at each step. Each `T7R` delta uses its actual parent on the active branch. Normal games have one full opening. The writer starts a fresh full frame at the safety limit of 4,096 consecutive patches. Retain every ancestor when copying a recording. Rewinds authenticate branch links even across full frames.

Since schema 29, Rust reads [historical recordings](rust/archive/README.md) from signed `native_archives` payloads. The archived T7 v5 frames use Postcard and retain the original logical position digests and parent links. Empty markers stay empty. All playable games already have native checkpoints. Opening a game or browsing history never runs an importer.

Browsers with native gzip decoding request `compression: 'gzip'`. After checking access and filtering the active path, the [server](rust/server/src/native/matches/playback/tape.rs) compresses that perspective in one gzip stream at level 3. The JSON reply value is `{encoding: 'gzip', data: <base64>}`. A single stream can reuse repeated board data across positions. WebSocket compression remains off. Requests without gzip support, older servers and replies that would grow use the original JSON value.

The server checks the 32 MiB limit before compression. [The browser](ui/table/replayFile.ts) also limits the expanded stream and keeps the gzip bytes for current replies. An older reply upgraded in memory exports as JSON so its new messages are included. **Moves → Export replay** can save those bytes as `.json.gz` or write the decoded `.json`. Plain replies offer JSON only. Gzip provides no encryption. Both downloads contain the same private information.

## Decision

Keep recorded outcomes, their visibility and the private state needed to resume playable positions during the retention window. Use the installed card catalog for text, art and rulings. Do not archive old catalogs or images. The server reconstructs a position from an authenticated checkpoint and the intervening changes. The browser expands a downloaded sequence once before seeking.

If an operation paid out five credits in the recording and now pays four, the replay still shows the five-credit gain and recorded balance. Inspecting the card shows today's wording. That mismatch is acceptable. Never simulate a past move to reconcile the two.

Keep canonical card IDs stable across renames, errata and format rotation. Removing an ID entirely is a separate compatibility risk. Some [change summaries](ui/table/changeSummary.ts) and [animations](ui/table/installMotion.ts) assume a lookup succeeds. Before removing IDs, support a generic unavailable-card display and skip effects that require the missing metadata. Preserve recorded captions, outcomes and privacy. A hidden card must still appear hidden.

When changing required fields in the recorded views, adapt old records on read and test playback against a prior recording.

Identity feedback is optional. Source IDs on resource receipts and install events identify a public ability. A silent `recover` event names the source and destination seat without including a card name or a hand handle. The player's `identityAbility` descriptor supplies costs and once-per-turn status for the owner’s live controls. Older recordings lacking these fields still play with their existing receipts. The viewer does not infer a missing source from the prose, and live recovery checks the restored decision against its stored fingerprint.

Visible card faces can include `turnLimits` and `runLimits`. Each list records the ability labels and spent states at that step, including partial use on cards with multiple limits. Older recordings omit the markers. Replay never reconstructs usage from current card text or from the preceding frame.

## When to revisit storage

The complete requested perspective must fit within 32 MiB of uncompressed RPC data. If long matches hit this limit, serve independently readable pages of full positions with a bound on decoded bytes. Compression alone won't change the limit.

If paging is introduced, follow the active parent path and filter for the authorized seat before compression. Bind each page to the match, head, branch and perspective. Recheck completion and permission on every request. Discard cached pages on a seat change or rewind. Keep the previous position in memory for animation across page boundaries.

### PostgreSQL storage

For current frame measurements see the [Rust storage comparison](rust/PERFORMANCE.md). The [TypeScript reference fixture](tests/server/playback.test.ts) uses a PostgreSQL trigger to count every insert and update, including transient row versions. It requires one insert per decision, zero ordinary rewrites, null input keys and a single opening state. It compares logical bytes written and retained `pg_column_size` values against full snapshots of the same perspectives compressed independently at level 6. Both totals must stay below half the snapshot baseline. These measurements exclude other tables and columns, indexes, WAL and physical disk overhead.

The same fixture compares restored prompts and recorded views with an uninterrupted game. Two clients alternate writes to check that a one-move handoff reads just the head on each replica. Larger gaps and cold restores must fetch each missing position only once.

### Portable file sizes

In the original v2 to v3 comparison, Hard AI played both starter decks with seed `playback-size`. The 288 plays plus the opening board reconstructed identically in all three views. Byte counts include the full download envelope, before base64, using Node gzip at its default level for both formats. This measures one match. The server uses level 3 for interactive requests.

| Perspective | v2 JSON | v3 JSON | v2 gzip | v3 gzip |
| --- | ---: | ---: | ---: | ---: |
| Corp | 2,923,780 | 315,823 | 63,991 | 20,556 |
| Runner | 2,503,630 | 278,279 | 59,495 | 19,860 |
| Both | 3,285,033 | 334,641 | 82,670 | 23,295 |

### Earlier storage experiments

Hard AI played both seats under build `01510e0`, with no spectator or rewind. Larger matches may differ substantially. Sizes are decimal kB rounded to the nearest kB. Each block is a JSON array of up to 32 positions. Server measurements include all recorded perspectives and the menu. Runner measurements contain only the filtered view. Neither includes decisions, database overhead, the archive envelope or assets.

| Seed and decks | Positions | Server, previous DEFLATE 1 per position | Server, DEFLATE 6 blocks | Runner, raw | Runner, DEFLATE 6 blocks | Runner, patches in DEFLATE 6 blocks |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `replay-size-1`, built / docklands | 233 | 789 | 172 | 1,098 | 57 | 41 |
| `replay-size-22`, adv-nbn / adv-shaper | 791 | 3,002 | 648 | 4,028 | 195 | 122 |

The patch experiment starts each block with a full position, replaces changed arrays and updates or removes individual object fields. It saves another 16 and 73 kB respectively on the Runner pages. Zstandard level 3 on full Runner blocks used 44 and 125 kB. These are payload measurements only. Check CPU, peak decoded memory and seek latency on long games and phones before choosing a codec.

If paging becomes necessary, start each page with a full board and constrain its changes to one perspective and schema. No page should require another page to decode.
