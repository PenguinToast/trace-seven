# Replays, live recovery and saved game compatibility

## What ships today

- For a game update, check [pending decisions](#an-update-while-someone-is-choosing) and [run both recovery checks](#checking-an-update).
- For a new ability or interaction, follow the [native checkpoint and disclosure rules](rust/README.md#native-checkpoint-format) and test [record visibility](#evolving-replay-records).
- For an old backup, check [conversion requirements](#upgrading-stored-recordings). The [portable file format](#portable-file-format) has a separate importer.

Rust stores playable games in `native_matches` and `native_steps`. A [signed checkpoint](rust/README.md#native-checkpoint-format) restores the private position, active abilities and outstanding decision. Playback reads only recorded facts visible to the viewer. Historical games and closed rooms use authenticated `native_archives` recordings, including retained forks, results, puzzle snapshots and original sharing grants. A recording without a playable checkpoint supports authorized history only. The server never invents missing moves or replays inputs to reconstruct that position.

Use the [native recovery procedure](deploy/README.md#native-database-recovery) for a managed restore. The browser still exchanges [version 3 replay files](#portable-file-format). That version identifies a playback format.

New finished views carry an optional `winCondition` code alongside the recorded `reason` caption. Progression and match controls use the code, and [the result reader](outcomes.ts) recognizes captions from older recordings. Resource receipts identify a single source card only when the viewer can already see its name. Older receipts without this ID remain separate from card destinations.

Live boards, archives and portable replays share the [transcript row format](data/transcript.json). Each entry carries a message and the event links visible to that viewer. The browser renders it in the selected language. Plain English output uses the same message. An expanded board’s `raw` and `log` fields are derived views. Never recover a card, payment or decision from those strings.

Readers discard known spelling flags from earlier recordings. New writers omit them. The importer checks an old expanded caption against its message before converting it. Text with no recoverable message stays literal. Reading a recording leaves the authenticated original intact. [Shared examples](tests/engine/transcriptRows.json) exercise both readers.

The server validates the same projected rows for live delivery and playback. An explicit card ID must match the disclosed title and face, including inside a list. The [former Heist titles](data/formerSystemTitles.json) belong only to the corresponding system’s prints. Older title-only references remain readable. Public Archives reveals use the same print helper as other journal entries.

When combining consecutive views from the same seat and branch, use the change in `logCount` to identify new entries. Without counts, match the longest shared suffix and prefix of structured rows. Identical captions can have different speakers, causes or card links. Compare rendered text only when a window has no structured rows. Two identical uncounted windows remain indistinguishable from a decision that added no visible entry.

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

When a direct trash pays for or completes an action, record the public event reference and the role (`cost` or `result`). Carry that reference through any suspended choices. The trash points to its parent event and keeps its own identity. Reactions and cards lost with a host keep their own entries. Older trashes and prompts can lack the link. Display those trashes individually. A hosted install or move records the destination host’s handle. Resolve its location and visible name on that viewer’s board at the time of the move.

The match log shows recorded click costs on the action line in both player and spectator views. A repeat count applies to the whole line, including its cost. Refunds and extra run tolls keep their own entries. A play or install keeps its cost through replacement and funding choices until its public event is recorded. Older games show the costs they recorded. The viewer never assigns a click to a draw or install based only on the change in a player’s balance.

Record the public source of an outcome separately from its target. The current ability carries the source and its audience across choices, nested reactions and cold restores. A self-effect needs no second copy of the title. When one card grants a play, the play names the granting card. The played card owns its effects and later notes. A direct access names its source for viewers entitled to see the access. Ordinary accesses belong to the breach. Run traversal, paid windows, access decisions and automatic cleanup have their own scope. Keep delayed triggers and special costs with the card definition.

Payment and the action’s optional `price` receipt share a [price quote](rust/rules/src/terms/price.rs). Use the card’s cost or modifier hook for passive effects. The engine checks that the signed contributions sum to the rule’s adjustment before applying the zero floor. It combines hidden contributions into one anonymous amount, applies increases first and caps discounts at the remaining cost. A missing contribution is an error. Suspended payments retain the public printings and applied amounts. A card that exchanges another payment for a rez discount reports its actual saving.

The receipt carries the starting cost, the amount paid, the applied modifiers and any additional rez cost. Corp installs start from the public installation fee. A hidden rez cost is linked only when the rez succeeds. Funding accounts stay in the resource ledger. Replay displays the recorded receipt without recalculating prices from the current board.

On every change to stored credits, `bankUid` identifies the public copy holding them at the time. This includes loads, recurring refills, withdrawals, payments and expiry. The account can differ from the card that caused the change. Private accounts omit the handle. Earlier records may lack it even for a visible card.

[Rust](rust/server/src/native/matches/playback/detail.rs) records the selected move and its terms. The [browser](engine/playbackMove.ts) decodes that fact and localizes the caption. A replacement lists the removed copies. Match each visible handle and printing against the viewer's board immediately before the move to display its former position. If that match is missing, keep the recorded name without guessing a position. A private move supplies no replacement list. Counter boosts carry their strength gain. Older boosts without an amount used a gain of two.

[Historical card captions](engine/legacyCardCaptions.ts) recover public card names from exact, reviewed templates when promoting a replay or displaying an existing structured message. The viewer’s language determines the printing. Supplied arguments remain literal, and the recording retains its original English wording.

A selected break stores a quote. Its `cardPayment` names the card cost or is explicitly null. A trash or hosted flip records the actual cost under the paying invocation as soon as it happens. A pause can separate payment from the result. A second effect that trashes the same card proves nothing about the price. [Break captions](ui/table/replayBreak.ts) check each activation against its own spending and the resolved rows. A virus counter can come from a different card. Its payment still belongs to the same invocation. When a debit is missing or a selected row changed identity, show only the quote. Only older recordings that omit the field use the earlier board comparison.

A subroutine change includes `previousRows`, one earlier visible position per new row and null for an inserted row. Rust matches grants by their origin before projecting the change. The browser can distinguish two copies of the same subroutine without receiving a hidden grant identifier. Older frames use public row handles when available.

The [shared link reader](engine/recordedLinks.ts) restores event references for browser replay files. In a compact board, `via` means that the event or resource change uses the same card as its immediate cause. The marker specifies the original disclosure and role (print only, source copy, identity or funding account). Each new event carries its own cause. A resource debit can borrow a disclosed source from its parent event. Older receipts can refer to a caption by its exact ordinal. A different payer, a hidden source or a source outside the window keeps its independent representation. A trash with a cost or result role identifies its owner through the event’s cause. A paid boost links to its payment through its cause.

An unreadable format, move or position raises `ReplayReadError`. When the server advertises a different browser build, the tab can reload a personal, shared or admin replay at its bookmark. It records the attempt in session storage until the browser and server agree. If automatic recovery is unavailable, the deploy notice or an open dialog offers a manual refresh. Permission, expiry, transfer and size errors retain their own diagnostics. A seat link can use `step=last` or `step=last-1` until the recording resolves it to an absolute step.

A [native checkpoint](rust/README.md#native-checkpoint-format) preserves the journal and private rule state, including pending payments. Rust projects resource, click and advancement changes for each viewer when reading that step.

The browser decides which entries to combine, how to label subtotals and which details to expand. These choices stay out of recordings. Older downloaded files remain readable. The log omits unlinked legacy resource details and shows unlinked ice instructions separately. The [match log audit](CHECKS-archive.md#match-log-ownership-checks) checks attribution in new games.

A play can have a result that becomes known on a later move. Fully Operational records its repeat count after the first effect resolves. The note’s optional `playAt` points to the play in that viewer’s transcript. The [match log](ui/table/logReceipts.ts) adds the note to the play’s caption when both entries are visible. Earlier replay steps still show the original play. Without a matching play or link, the note stands alone.

**Rejoining a table** · The [live log](ui/table/useLiveLog.ts) starts with the last 64 recorded steps and the preceding board for context. The [server](rust/server/src/native/matches/timeline.rs) checks the branch and viewer on every request and sends only that perspective, without moves, menus, decklists or deck order. The browser uses the same projection as replay and retains the resulting lines and details. The board shows the available captions in batches of 32 as you scroll up. When you reach the earliest cached entries or open the full log, the browser reads the remaining history in forward pages. Both views share these pages. A failed read leaves the recent entries available and offers **Retry**. New moves append locally while history loads. If an update skips moves, the hidden log marks unread activity and suppresses the incomplete preview. In a replay with both hands visible, the selected seat determines which draws you can inspect throughout the log, including after a seek or board flip.

A rewind, gap or change of perspective starts a new read. A disconnected spectator retries after the new connection receives an authorized board. During a rolling deploy an older server may return captions alone. The browser keeps any details it already received. Paging bounds the data sent to the browser, while the [native reader](rust/server/src/native/matches/timeline/storage.rs) checks the branch and materializes the page with its preceding context.

### Recorded presentation

Use the recorded value to render extra access and deposit choices. A power
payment, a virus limit and a free access can give the same gain. The replay
keeps their meaning alongside the quantity or agreement. A row choice records
the operation and the row in that layout. Ranking and copying do not imply
a firing. A choice that trashes a breaker identifies that copy. A later
choice of a protected row carries no second charge. Access quotes retain
credit and click prices and any additional
costs visible to the actor. An older download may lack those details.
[The move reader](engine/playbackMove.ts) can still render the saved facts
without searching the log for a price, source or row.

[Shared action descriptions](rust/server/src/native/matches/portable.rs) resolve a
Corp install destination and an access decision in the position before the
move. A hosted install names its host instead of a server. Hosting, removing
and discarding without trashing during access are different abilities. Each
identifies the tool, the accessed card and its own price. A central access
can disclose a print without identifying a physical copy in HQ or R&D.

Puzzle scripts bind visible copies by one-based board location. The reader
checks each location against the acting seat's current menu and strips private
selectors from demonstrations. Older scripts can omit access terms, name a
host ability without a mode or use the earlier selection form. A saved
`host/<handle>` destination is accepted only when that exact destination
is offered. Never substitute another copy based on its title.
For a central pick, the private selector binds the pile being breached.
Old scripts named the attacked server, which can be different after a
redirect. Replays show the server the Runner was actually accessing.
For Runner hosts, the selected rig placement and its quoted cost are
separate from the initial install price. Choosing or declining a host
binds an available final quote. Further memory or X choices stay open.
Replacement plans bind the quote after the selected removals. Removing
the last ice can waive a tax. Removing a program can cost a discount.
A later choice of X or discount split stays open.
The recorder also binds an exact steal or trash price when a click or
supplementary payment is absent. Adding one expires that selection.
Keep support for these selectors on every reader, including rollback builds.

[Migration 29](deploy/README.md#older-backups) retired the [original v3 storage](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/REPLAY.md#original-v3-storage) tables. Portable files still carry viewer-specific boards. Verify every position, since a visibility error can expose a private card for a single step.

The [compact replay writer](engine/playback.ts) reuses visible cards, players and servers within one recording and perspective. It counts every encoded delta and the full UTF-8 size of every expanded board, even when a delta is empty. Both totals have a 32 MiB limit. Only the sizes of unchanged fields are cached. Live views, log redaction and expanded legacy views use independent copies wherever controls, deck order or captions can change.

The optional `cardBacks` object contains the public design names for `corp` and `runner` from the match seats. Every perspective uses the same pair. A missing or unknown back displays as Classic.

The optional `printings` header maps canonical card IDs to [printing codes](poolPrintings.ts). The owner selects the printing when readying up or starting solo. Corp and Runner designs have distinct IDs. [Replay collection](engine/replayPrintings.ts) includes a choice only if this perspective saw the design on this branch. Unknown codes are discarded. With no saved choice, the seat’s pool determines the art. Each viewer still sees current text in their own language.

The server and file reader use the same [disclosure inventory](data/printDisclosures.json) on the final projected board. A field path visits each element of a list. A full face includes its remembered print and hosted cards. A reference such as an Archives reveal supplies only the named ID. Event fields belong to specific event kinds. A prompt, a proposed name or an unplayed action cannot add artwork to a replay. Full information can include deck order. Separate decklist grants on live snapshots do not carry over to a replay.

The optional `cardAnimations` header maps each seat to public choices from the [design catalog](cardAnimations.ts). For accounts, ready and solo requests accept only valid card and design pairs and omit unearned designs. New guest deals and rematches omit both personal card backs and animations. Matches already dealt retain their choices. Playback neither checks current ownership nor awards achievements. Private unlocks and pending goals stay out of recordings. A seat publishes its selections independently of its deck or hand. Every perspective uses the playing side and card ID from the public play event. Imported files discard unknown choices. Older recordings and cards without a choice keep the standard reveal. Neither header contains images or card instance IDs.

The [playback writer](rust/server/src/native/matches/playback/tape.rs) maps a reported revision to a zero-based `reportedMove` for admin playback. See [Resuming a live match](#resuming-a-live-match) for retained forks.

A recorded reply keeps the acting seat's visible source and the value of
the decision. The optional localized `instruction` explains what that
value means. A power-counter offer records the chosen quantity even if
the table used a yes/no button. A virus limit can allow the same number
of extra accesses without spending counters. A deposit of zero still
identifies the card and the transfer. The other seat receives a private
move. Puzzle demonstrations ask the same recorder after matching the
script against the current menu. Older files with only a number or an
answer keep that value. No payment is inferred from a caption.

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

[Rust reward progress](rust/server/src/native/matches/rewards.rs) follows the live game. A rewind rolls progress back to the target revision. Playback and recovery award no achievements.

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

A break request can span several decisions. The first activation supplies the request key. The Runner’s recording and the full recording carry `breakActivations` linking each subsequent pump or break to that request, including activations that pause for a choice of account. Each invocation still owns its individual debits. The link is optional on disk and excluded from decision signatures. An older paused payment can finish without it.

For example, Hantu can wait for a choice between its own virus and Hivemind’s. Show the requested rows while waiting. At the decision that actually breaks them, keep the donor choice and show the receipt only if the linked activations, payments and rows agree. A missing link or incomplete debit cannot be repaired from the next use of the same card. Older recordings can confirm a break within one decision.

Each resolved break pairs its positions at resolution with opaque `rowIds`. Compare these with the rows in the request frame. If A moves from slot 2 to slot 1, it still fulfills the request for A. A new row in slot 2 does not. When the choice changes, show the linked payments and the positions actually broken separately from the request. Older events with no row handles can use positions while the requested layout stays stable. An ambiguous remap cannot prove completion.

[Break captions](ui/table/replayBreak.ts) distinguish the submitted quote, the rows that actually broke and the amount paid so far. A boost can spend credits before a single row breaks. Each frame includes only evidence visible through that frame. If an interrupt finishes and resumes its parent in the same frame, keep both results under their own requests. The [cost display](ui/table/breakPayment.ts) calculates one breakdown for the card, panel and command label. Confirmed receipts use the same arithmetic with actual debits. Strength and break costs each retain their credits and counters, even when the two instructions use different counter types.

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

An authorized `matchTotals` request or the [retention worker](rust/server/src/native/matches/retention.rs) can count the completed branch. The saved scorecard belongs to that branch. A rewind clears it and a delayed request cannot attach the old totals to the new result. An expired recording can supply only totals already saved.

#### Sharing and rewind

At a multiplayer finish, [the writer](rust/server/src/native/matches/store.rs) reads each registered player’s **Automatically share my replay view with my opponent** setting. It defaults to on. Each grant lets the opponent watch and export that seat’s private view. Two grants also unlock **Both**, including both deck orders. Changing the setting affects future finishes only. A player who opted out can grant access from an individual result. A pending request from an older version still requires agreement.

A private bookmark such as `/match/<id>/replay?step=27&view=runner` requires seat access. [Share replay](ui/table/ShareReplay.tsx) creates a separate `/replay/<id>?step=27#key=<secret>` link. The move selects the starting position in the full recording. It uses the contiguous playback index, with 0 for the opening deal. The server resolves an older `move=27` link against its original branch index after checking access. The browser then writes the corresponding `step` address. The mapping travels separately from the file. The server chooses the perspective from the [stored link](rust/server/src/native/matches/links.rs). A multiplayer player can publish only their own seat, even with both grants. A solo player can publish any available perspective. Heist prep stays Runner-only.

Each player has one link per game. Any signed-in player with it can watch and download the replay. The owner can also allow guests. Replacing or revoking the link invalidates all its move URLs. Access ends at recording expiry or when a solo rewind discards the branch. Multiplayer rewind closes permanently once either seat shares a view or creates a link. Recipients keep any recording already loaded or downloaded.

For a [historical link](rust/server/src/native/matches/legacy/sharing.rs), Rust uses the original signed grants until an owner changes them. The replacement grants live in `native_archives.replay_links`. Revoking the last link keeps an empty grant set for that branch so the original key stays revoked. An existing native match takes precedence for all player access, including after expiry.

The live match stores the seat and earliest eligible parent for an instant rewind. Each decision either extends that seat’s window, starts a new one for the other seat or closes it when information is revealed. The server checks the selected parent against the active branch. Reversing an opponent’s response by agreement or seeing them undo it cannot reopen your earlier window. The multiplayer notice contains only the initiating side, number of decisions, restored turn and branch. Neither the window nor the notice is part of an exported replay.

The [native frame cache](rust/server/src/native/matches/timeline/storage/cache.rs) checks the saved bytes and branch before reuse. Earlier deployments invalidated cached games and log readers by incrementing `recordingEpoch` in the same transaction as a recording rewrite, even when the branch and head stayed the same.

## Resuming a live match

The [Rust reader](rust/server/src/native/matches/timeline/storage.rs) follows the selected head in `native_steps` and authenticates the frames before expansion. Each [T7R frame](rust/live/src/manual/save/step.rs) binds the match, deal, formats and revision to its contents. A patch also authenticates its exact parent. A rewind restores a verified earlier position and issues fresh choices on a new branch. No recorded command runs again.

Live play, rewind and release preflight use the same continuation and payment checks. The [Heist owner](rust/server/src/native/matches/heist/tests/recovery.rs) can watch and concede an unfinished Runner game if the authenticated head can still be read as a recording but its continuation or recorded payment terms are obsolete. The reader uses the same verified frame and grants no ordinary moves. A missing required payment proof, invalid frame, broken parent link or projection failure grants no concession. Playback alone never grants permission to close a game.

[Playback](rust/server/src/native/matches/playback/stream.rs) projects the authorized view at each recorded position. A linked report can retain a fork through a rewind. For a game copied to native storage, an [older report](rust/server/src/native/reports/pinned.sql) can still identify an archived fork when the native step is missing and the reported branch, deal, ownership and retention checks pass. This admin path grants no additional player access.

### An update while someone is choosing

Rust restores the recorded decision and builds the menu with the installed rules. A [signed choice](rust/server/src/native/matches/board/keys.rs) binds the match, branch, head, seat, decision and individual offer. The server checks it against the current legal choices. A changed offer can invalidate a button without advancing the board. A successful save check establishes that the decision can be resumed. It does not compare the rendered menus.

### Pinned rules and public formats

Rust keeps the pool version and both public deck formats in the saved game. It uses the [room or solo pool](rust/catalog/src/pool.rs) for legal card names and subtypes. Preserve both formats and the original pool on a rewind. The installed rules resolve future choices.

### Checking an update

For a current local database run `npm run check:saves` from `game/` with `DATABASE_URL` pointing at the private restore. The [Rust checker](rust/README.md#checking-native-saves) authenticates playable heads and eligible rewind targets under the candidate build. Require zero blocked games.

For a [managed restore](deploy/README.md#native-database-recovery), run `trace7-server --check-saves` and `trace7-server --check-archives` against the same copy as the restricted runtime role. The [archive check](rust/server/src/native/recordings/verify.rs) requires `PUBLIC_ORIGIN` and `GAME_MULTI_ACTIVE=1`. It verifies signatures, retained branches and report markers. Require both checks to pass and reconcile archive counts with the backup. After retirement the checker cannot compare the recordings to the original tables.

To exercise private choices, accepted rewinds and solo ownership across Rust replicas, build the release server and run `env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types rust/checkResume.mjs` from `game/`. The [test](rust/checkResume.mjs) uses a disposable schema and the same save verifier.

### Compatibility fixtures

The Rust tests read [frozen synthetic saves](tests/recovery/positions.br) and compare subsequent play with [reviewed outcomes](tests/recovery/cases.json). The [inventory test](rust/live/tests/recovery/inventory.rs) checks the [strongest recorded evidence](tests/recovery/coverage.json) for each decision, ability and mechanic. From `game/rust`, run `cargo test --locked -p trace7-archive --test recovery` and `cargo test --locked -p trace7-live --features checkpoint --test recovery`.

| Level | What the test exercises |
| --- | --- |
| History | Every recorded prefix of an opening and its deltas. Scenarios cover Konjin, Winchester, Humanoid Resources, Týr, Tributary, Self-modifying Code and Warehouse. |
| Match | A complete prepared position and its recorded forks, including subsequent decisions. |
| Isolated | A decision and its direct answers without requiring a whole turn. |
| Settlement | How a rule finishes after a child returns. This alone establishes neither a playable interruption nor that the rule can only run synchronously. |

Keep the original bytes when correcting an unresolved effect. [Hash checks](rust/archive/tests/recovery.rs) pin the inputs, expectations, coverage, owner links and historical print IDs independently of the current writer. The [ownership tests](rust/archive/src/resolution/owners/tests.rs) also reject missing, duplicate and impossible continuation owners. Add new interruptions to focused Rust scenarios and test a cold restore there.

[Historical print IDs](tests/server/printIds.json) stay reserved. Add new prints to this list. When merging designs or retiring a card, register its old ID in the [catalog](catalog.ts) with a surviving display ID or its own display metadata. Historical entries retain the recorded ID for imports, board references and captions. They cannot enter a deck or live position. Migrate still-playable games before removing a rule they require.

### Adding rule state

For Rust, preserve the [typed checkpoint and event journal](rust/README.md#native-checkpoint-format), check [who may see the position](rust/README.md#who-may-see-a-position) and exercise the next choice after a cold restore. Compare the resulting state and each authorized perspective with uninterrupted play.

Ice encountered from HQ or R&D gets a temporary public handle and face. The original card stays in its pile. Break plans target the current encounter. The board, receipts and replay use that same public handle. [Puzzle scripts](puzzles/locations.ts) address the active ice by its design and the portable slot `encounter.1`. An opponent reply records the design and occurrence without a physical copy or installed position.

## Retention

The [native server](rust/server/src/native/matches/timeline.rs) sets `openExpiresAt` on the deal and renews it on each move or applied rewind. Both players share one deadline. Viewing, chat and rewind proposals leave it unchanged. A day is 24 hours.

| Unfinished game | Time since the last move |
| --- | --- |
| Learn to play, campaign including practice, official and community puzzles | 7 days |
| Skirmish, multiplayer and Heist | 30 days |

Finishing clears the open deadline and sets `replayExpiresAt` 90 days ahead. The [server](rust/server/src/native/matches/retention.rs) caps `reopenExpiresAt` at the final move’s `lastActiveAt` plus **30 minutes**. The [existing restrictions](#sharing-and-rewind) can close rewind sooner. Both the proposal and its approval must be made before the deadline. Chat, votes and viewing leave it unchanged. Expired requests stop blocking sharing and rematches immediately. Reopening clears both deadlines and starts a new open period. Finishing again starts both clocks afresh. Undated legacy finishes are closed to rewind.

After this window, a finished puzzle remains available for review. Restarting it creates a fresh attempt under the usual quota and invitation checks. The saved solution line, earlier solve and recording survive.

The [Rust retention worker](rust/server/src/native/matches/retention.rs) sweeps at startup and daily, checking for newly closed rewind windows about once a minute in between. To finalize a result it authenticates the completed branch and computes totals before locking the match. It skips a locked or changed row. Finalization sets `playbackOnly`, clears pending timing and free rewind, and keeps the signed frames. The deadline closes rewind even when the worker has yet to finalize the row.

Earlier TypeScript deployments used a compaction worker to rewrite v3 positions and remove recovery data. A rollback cannot restore discarded state.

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

The [v3 format](protocol.ts) pairs each play with its visible result. The header stores `formatVersion`, `version`, `perspective`, `branch` and optional `deckFormats`, `printings`, `cardBacks` and `cardAnimations` once. Each entry in `steps` contains `move`, `board` and an optional `recordedAt`.

The [server](rust/server/src/native/matches/playback.rs) selects the writer once for an authorized export. Omission preserves the original v1 response. Explicit versions 1, 2 and 3 select expanded boards, compact boards and playback steps respectively. An unsupported or malformed version fails the request. The selected writer determines whether preferences occupy steps, whether captions are needed and how a bookmark maps to a move. Reading an existing file is independent of choosing a writer.

The [server reply reader](ui/table/replayFile.ts) keeps the admin report cursor (`reportedMove`), resolved link position (`bookmark`) and finished-seat scorecard counts (`opponentClicks`) alongside the recording. Each belongs to the request that supplied it. The [file importer](ui/table/importReplay.ts) ignores these fields even in older downloads. Both JSON and gzip exports rebuild the portable recording from the selected perspective.

The server stores `recordedAt` in the checksummed position at append time, in Unix milliseconds rounded down to the second. It stays outside the engine and follows the original step through reconnects, rewinds, log pages and replay exports. The log shows the same time for captions produced by one move. Timing preferences and opponent decisions with no visible board change have no timestamp in playback. The reader and writer compare the visible boards because a patch can repeat an unchanged empty event list. Missing times stay unknown, including in older files and matches started before recording began.

- The first move is `opening` with a complete board. After that, [moves](engine/playbackMove.ts) describe the selected play using the actor, card references, targets, quantities, modes, prices or subroutine indexes that apply. A quoted cost can differ from what actually happened. The recorded outcome is authoritative. Opposing decisions carry only the actor and `private`. The viewer can still describe public consequences from visible events.
- When the Corp selects a host as the install destination, the move records a visible card reference in `host` and leaves `server` absent. Older readers can omit the optional host and still describe the install. As with a server install, the Runner receives a private Corp decision.
- [Projection](engine/playback.ts) omits prompts, offered actions, selections, shortcuts and timing controls. Pure preference changes take no step. A report or old bookmark pointing at one opens on the preceding board. Actual passes and responses still count. The [Rust playback writer](rust/server/src/native/matches/playback/tape.rs) builds a tape for the authorized perspective from the recorded positions. Changes to the Smart policy or menu wording never require re-simulation.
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

A selection can carry a `purpose` such as `forfeit` or `trash`. The server
reads the original choice and its payment terms before applying it.
Ordering abilities can include an `instruction` message on each visible
source in `targets`. Two targets can refer to the same physical card.
For example, Algo Trading can take a deposit and check for interest in
either order. Preserve the order in the record, including every repeated
source. Deck ordering still identifies cards alone.

The browser renders these messages in the viewer’s language. Older
records without instructions retain the card labels they captured.
Keep private moves private and omit live trigger keys, pending actions
and forecasts of what the ability could pay right now.

### Evolving replay records

A payment records a card with a reference or a pool or run account
without one. Every contribution in `remaining` follows that same rule.
An access surcharge belongs to its specific operation. For example, a
discard-only instruction needs a source, target and count, while a
Stealth trash records its credit amount and the power counter. A reply
carries its amount or answer. A central access names the server. The
[reader](engine/playbackMove.ts) derives the TypeScript variants and
their validators from the same field declarations. Preserve meaningful
zeroes and reject contradictory known operands even when an extension
field can be ignored. Render the current wording from the accepted facts.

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

A fresh schema 30 database needs no conversion. Use the [native restore procedure](deploy/README.md#native-database-recovery) for schema 29 or 30. For [older backups](deploy/README.md#older-backups), keep the original intact and work on an isolated restore using the archived tools for its release. The conversions below prepare the original data for the schema 28 converter and cannot produce a playable current database on their own.

Pre-v3 positions need the tools from the archived **release 183** image. Keep that image or its source available for as long as those backups exist. Downloaded replay files use the [browser importer](#older-downloads-and-browser-clients) and need no database migration.

1. Keep an untouched backup. Use the release 183 image with its original build and release number. Point `DATABASE_URL` at the restored database, with no serving replicas attached. The converter requires PostgreSQL schema migration 10. For live saves predating match schema 4, use their corresponding historical upgrade tools first.
2. Run that image’s save preflight and preview the playback backfill with `--dry-run`. Resolve any blocked or invalid games. Review any playback-only positions, which can still be viewed but cannot become a live rewind target.
3. Run the same playback backfill with `--apply` on that copy. Each match commits separately, including retained report branches. An interrupted conversion can be rerun. Pruned positions stay empty.
4. Repeat the release 183 dry run and require zero `needsBackfill`, `busy` and `invalid`. Repeat that image’s save preflight. Resolve blocked games before proceeding to [message migration](#migrating-v3-messages).

### Migrating v3 messages

Production and the development database completed this conversion on December 8, 2026. A second scan found no pending changes or blockers. The converted TypeScript database uses structured captions on queued actions and rewind proposals, and structured entries in every recorded log. The browser still handles earlier downloads. See the [verification results](CHECKS-archive.md#completed-message-migration--december-8-2026).

For a backup that predates the conversion, use the converter from the archived **release 197** image on an isolated restored copy. Finish any pre-v3 conversion first. Keep the original backup untouched.

1. Point that image’s `DATABASE_URL` at the copy. Run its message migration with `--dry-run` and run its save preflight.
2. Resolve pending proposals, ambiguous designs, missing move facts or failed checksums before proceeding. The converter reports blocked match IDs without disclosing captions or hands. It preserves each perspective, private engine state, recorded offers and the original English.
3. Run the same message migration with `--apply`. Each match commits separately under a lock. The converter verifies rewritten positions, preserves pinned branches and updates rewind labels without reconstructing pruned frames. Rerunning after interruption is safe.
4. Repeat the preview and require zero changes, stale matches and blockers. Repeat the release 197 save preflight and require zero blocked saves before the [schema 28 conversion](#upgrading-stored-recordings).

### Rollback

A database that has reached schema 29 requires a [compatible Rust build](deploy/README.md#native-database-recovery). Keep the verified pre-upgrade backup. Restoring an earlier snapshot requires reconciliation of every intervening write.

For historical TypeScript databases, the message migration requires release 197 or later. The rollback build must also support the designs and rules in each saved card pool. Release 268 cannot resume games that use the new historical or Reboot designs. Release 183 is for [offline conversion](#upgrading-stored-recordings) only.

Before switching versions, run the [save preflight](#checking-an-update) with the target build. Check that the installed rules can resolve pending decisions. Release numbers alone cannot establish compatibility. During overlap either replica can handle a move, so drain the outgoing build promptly when changing rules.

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

For current measurements see the [Rust storage comparison](rust/PERFORMANCE.md). The earlier v3 benchmark used a PostgreSQL trigger to count every insert and update, including transient row versions. It required one insert per decision, zero ordinary rewrites, null input keys and a single opening state. It compared logical bytes written and retained `pg_column_size` values against full snapshots of the same perspectives compressed independently at level 6. Both totals had to stay below half the snapshot baseline. These measurements excluded other tables and columns, indexes, WAL and physical disk overhead.

The same fixture compared restored prompts and recorded views with an uninterrupted game. Two clients alternated writes to check that a one-move handoff read just the head on each replica. Larger gaps and cold restores had to fetch each missing position only once.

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
