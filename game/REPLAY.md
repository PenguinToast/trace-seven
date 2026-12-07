# Watching a recorded match after a game update

## What ships today

PostgreSQL keeps one history for watching, resuming and rewinding a match. The opening contains the full position. Every later step stores the changes from its parent. Playback reads the recorded facts visible to the viewer. To keep playing, the server also restores the pending effects and opens the outstanding decision. Neither operation repeats historical inputs in v3.

New finished views carry an optional `winCondition` code alongside the recorded `reason` caption. Playback keeps the original wording. Progression and match controls use the code, and [the result reader](outcomes.ts) recognizes captions from older recordings. Resource receipts identify a single source card only when the viewer can already see its name. Older receipts without this ID remain separate from card destinations. The log stores structured events. The browser renders them in the selected language. A spelling flag preserves historical English variants when needed.

| Layer | Contents | Used for |
| --- | --- | --- |
| PostgreSQL `matches.data` | Seats, decks, seed, scenario, current head and branch, result, recovery build ID, sharing grants and replay links | Finding a match, authorizing access and setting up recovery |
| `steps.frame` | One move and one [position delta](engine/stateDelta.ts), plus the producing build, parent revision, reversibility, SHA-256 position hash and any offer fingerprint or extra decision detail | Playback, inspection, rewind and live recovery |
| `steps.key` | Null in v3. Older recordings carry a private input transcript here until conversion. | Temporary compatibility with existing matches |
| `decisions` | Turn, phase and AI memory references. A discarded step can keep its caption here after its frame is cleared. | History index, rewind and AI recovery |
| Replay RPC and download | Plain or gzipped version 3 JSON with one authorized perspective, an opening board and a sequence of moves and board changes | Read-only playback without a rules engine or the original action menus |

The optional `cardBacks` object contains the public design names for `corp` and `runner` from the match seats. Every perspective uses the same pair. The server stores no images or per-card cosmetic data. A missing or unknown design displays as Classic.

[The writer](server/matchStore.ts) inserts the [v3 payload](server/boardStorage.ts) once at each decision boundary. Automatic actions can resolve within a step. Accepting the next move leaves its parent untouched. A branch after rewind points at the restored revision even when there is a gap in the database sequence.

A position contains two kinds of data, updated together in one delta.

- [Observable facts](engine/observables.ts) include the board, calculated values such as ice strength, reveals, log messages and event coordinates. A shared value appears once. An audience mask records who can see a private value or which version they see. For example, the Corp and an omniscient viewer know a card in HQ. The Runner sees an anonymous slot until an authorized reveal. Spectators have their own handles. Closing spectator access removes that audience from subsequent positions.
- [Private rule state](server/engineState.ts) includes hidden zones, card references, the random cursor, pending questions and remaining effects. The engine takes balances and rolling transcripts from the observable facts. A finished position has no pending effects. Earlier playable positions on that branch still support permitted rewinds.

**Replica handoffs** · Each replica keeps up to 64 recent games and their materialized positions in memory. A replica one move behind can advance from the head row alone. For a larger gap the server follows the missing parent links in one query. A rollback discards the affected cache entry. A rewind starts a new branch.

**Cold reads** · A fresh replica walks the selected branch once from the opening, applies the deltas and verifies the requested position. Only the destination needs live rule handlers. The stored parent remains the basis for the next delta even when the installed build projects different facts. A cold seek also starts at the opening. Sequential exports and logs carry the prior position across batches. An open log keeps its last position for incremental reads. PostgreSQL needs no periodic board checkpoints.

AI recovery checkpoints are separate. If the checkpoint is identical to the parent's, `decisions.memory_rev` points directly to the full checkpoint on that branch. A waiting player can change timing and funding preferences without another board. The server keeps the latest values privately until the next input or rewind. [The transcript](engine/transcript.ts) keeps a rolling log plus the whole latest decision. The viewer animates adjacent positions using events and board changes. Exact timing, gestures and intermediate boards inside automatic sequences are absent.

[The reader](server/history.ts) follows parent revisions back from the head. Once the rewind target has been reconstructed successfully, the same transaction clears discarded AI checkpoints and, for unreported steps, the position payloads above it. Parent links and decision captions remain. Replay indexes are contiguous. Database revisions can have gaps. The server masks private choices and central access handles. A download contains the chosen plays visible to that viewer. The seed, live actions, timing preferences, AI memory and private rule state stay on the server.

[Submitting a linked report](server/bugReports.ts) marks the recorded path through the captured head with `steps.reported`. This keeps the frames and their decisions available through a later rewind without copying them or extending recording retention. [Admin playback](server/adminPlayback.ts) follows that line and maps the reported revision to a zero-based `reportedMove` in the omniscient replay. If the game continues on the same branch, later moves are available too. Older boards already discarded before submission or migration cannot be restored this way. The usual expiry, full-information frame and size requirements still apply.

**Approach & pass** and **Rez & pass** each take one revision. The server checks the chosen action and records whether its follow-up was passed immediately. Only the acting player sees the shortcut in the decision caption.

If the Corp has priority between ice, the Runner’s input can carry a private fingerprint of the intended approach. It covers the destination, ice copy and rez state, position, paid choices and prices. Labels and display order can change. A plain Corp pass checks the fingerprint and the Runner’s current timing preferences. A match consumes the Runner’s pass in that same Corp revision and closes free Undo. A Corp play clears the instruction.

Recovery restores a pending fingerprint or the resulting position after a pass. The fingerprint stays private. An older interruption with no fingerprint still expires.

**Keep my pass** records a private fingerprint with the original pass for that seat and turn owner. The pending instruction survives recovery. Cancelling a kept pass is private, costs no revision and takes effect with the next input. Either seat can cancel on the same board.

**Plan next action** sends a normal pass. The server keeps the selection in the live match while the other seat decides. A second consecutive pass checks the same card, mode, price and destinations before recording a separate ordinary action. An intervening play, including a prepared response, clears the plan. Cancelling leaves the pass in place. Rewind drops the pending action, even when it returns to the waiting board. A recorded move never needs the planned button key. Spectators and replay files omit both shortcuts’ controls and private choices.

A multiplayer **Respond** takes a revision and closes free Undo. A direct response is bound to the current decision, card copy, mode, target and price. Its caption omits the selection. When the waiting player responds first on a combined Smart menu, the position already reflects the active player’s automatic pass. A game waiting for an explicit decision instead stays at that stop on recovery. An intervening play at such a stop clears the selection and lets the responder choose again.

**Prepare** is private to the waiting seat. Selecting, replacing or cancelling a response updates the same revision, without notifying the opponent or changing free Undo. Only the final setting accompanies the next input. The engine records a rule choice and a fingerprint of the offered plays, prices and destination. Recovery restores the pending instruction independently of button keys, display order and captions.

A preparation can survive a plain handoff or a pending cost or target prompt. The position hash covers the pending instruction. Once it takes effect, the delta records its consequences. A fulfilled play or pass closes free Undo. A prepared pause protects the same hidden information as **Pause next**. Rewinding cancels any plan on the restored branch, including one originally prepared at the target position. Spectators and exported replay views omit both the menu and the selection.

### Access after a game

At a multiplayer finish, [the writer](server/matchStore.ts) reads each registered player’s **Share my replay view with my opponent** setting. It defaults to on. Each grant lets the opponent watch and export that seat’s private view. Two grants also unlock **Both**, including both deck orders. Changing the setting affects future finishes only. A player who opted out can grant access from an individual result. A pending request from an older version still requires agreement.

A private bookmark such as `/match/<id>/replay?step=27&view=runner` requires seat access. [Share replay](ui/table/ShareReplay.tsx) creates a separate `/replay/<id>?step=27#key=<secret>` link. The move selects the starting position in the full recording. It uses the contiguous playback index, with 0 for the opening deal. The server resolves an older `move=27` link against its original branch index after checking access. The browser then writes the corresponding `step` address. The mapping travels separately from the file. The server chooses the perspective from the [stored link](server/replayLinks.ts). A multiplayer player can publish only their own seat, even with both grants. A solo player can publish any available perspective. Heist prep stays Runner-only.

Each player has one link per game. Any signed-in player with it can watch and download the replay. The owner can also allow guests. Replacing or revoking the link invalidates all its move URLs. Access ends at recording expiry or when a solo rewind discards the branch. Multiplayer rewind closes permanently once either seat shares a view or creates a link. Recipients keep any recording already loaded or downloaded.

The live match stores the seat and earliest eligible parent for an instant rewind. Each decision either extends that seat’s window, starts a new one for the other seat or closes it when information is revealed. The server checks the selected parent against the active branch. Reversing an opponent’s response by agreement or seeing them undo it cannot reopen your earlier window. The multiplayer notice contains only the initiating side, number of decisions, restored turn and branch. Neither the window nor the notice is part of an exported replay.

## Resuming a live match

[Recovery](server/recording.ts) follows the selected parent chain, verifies the SHA-256 hash of the materialized position and restores its [engine state](server/engineState.ts). The hash covers the private rules and each fact’s audience. A fingerprint in the opening also binds the position to the seed and decklists in match metadata. The server also checks the hash before projecting a recorded board for playback. A damaged position fails verification. A valid position can still be watched if one of its pending effects is no longer available.

A click action lasts until its last effect finishes. The match records the kind of action in `root.currentAction`, plus its target or attribution where needed. The active player owns the action. The turn rules count it once, after all of its effects finish. On a Corp turn an earlier Runner pass may depend on what changed during the action. Only that case needs a separate `responseBaseline` for timing.

The private [resolution](server/obligations.ts) describes a decision and what the game still owes. The [vocabulary](engine/intents.ts) has three parts.

- `choice` describes the information owed by a player. `facts` carries variable inputs such as the cards already selected, a sample drawn from a hidden zone or the credit sources already assigned. A named card type survives a change to the order of the buttons.
- `during` identifies the interrupted game transaction. A transaction can itself interrupt another. For example, a payment can occur during an access during a breach. A paid window keeps the timing point, priority holder and passes. A breach of the attacked server completes the run, while an off-run breach keeps its own access count.
- `effects` lists outstanding results in order at the point they become due. Resolve the choice first, then any effects at that level. Complete the enclosing transaction, including its remaining triggers, before processing the effects due on its completion. A new interruption takes precedence over later work. A terminal result can cancel it.

Each trigger records its event, source and any already matched abilities. The [reaction rules](engine/reactions.ts) restore control and original visibility. A public installed copy uses a single `$source` handle. A card that moved into a hidden zone retains its original public handle separately. The optional `by` on a transaction or instruction captures controller and source attribution for the interrupted ability.

For example, the Runner runs HQ, encounters [Konjin](engine/cards/ashes/ice.ts) and the Corp commits 1 credit. This is the complete resolution and the relevant fields from the root of a [test match](tests/server/continuations.test.ts). In this position reference 6 is HQ.

```json
{
  "root": {
    "currentAction": { "kind": "run" },
    "sealedBids": { "corp": 1 }
  },
  "resolution": {
    "choice": { "choose": "bid", "contest": "psi" },
    "during": {
      "trigger": { "event": "encounter", "from": { "$source": "qyE92y1Cl_YkyH" } },
      "occurrence": { "first": true, "passing": { "$ref": 6 } }
    }
  }
}
```

The Corp’s bid changes none of the resolution above. The [psi rule](engine/cards/shared/events.ts) reads the source from the active ability and knows whose bid is missing. A commitment of zero counts. The [row codec](server/boardStorage.ts) also uses a commitment present in this row’s delta to supply the historical bid amount. A settled bid without that delta, or a playback-only position, carries the amount directly in the move. Decoding either case needs only the one row.

Both balances remain unchanged until the Runner bids. A choice of payment source can then interrupt settlement. No earlier bid, cost or Smart timing decision runs again. On completion the encounter rules determine the next window. Changing the code that opens the encounter does not restart it. When the run ends, the turn rules account for the action.

### Ordered card effects

Suppose the Corp chooses “gain, then draw” on [Predictive Planogram](engine/cards/system_gateway/operation.ts). The credit gain triggers The Zwicky Group. This excerpt shows the optional draw and the mandatory draw still due once the reaction finishes.

```json
{
  "choice": { "card": "the_zwicky_group_invisible_hands", "choose": "draw", "side": "corp", "amount": 1 },
  "facts": { "$subject": { "$piece": "sUaCutnJ_P4ii2" } },
  "during": {
    "trigger": { "event": "agendaOpCredit", "from": { "card": { "$piece": "sUaCutnJ_P4ii2" } } },
    "effects": [{ "card": "predictive_planogram", "do": "draw", "side": "corp", "amount": 3 }]
  }
}
```

Declining draws three cards. Accepting draws one, resolves its reactions and then draws three. Neither answer pays the credits again. The full position also records the enclosing operation and its source. The [instruction interpreter](engine/instructions.ts) uses the saved amount directly. More specialized effects, such as placing counters only if a particular installation survived, use the printed rule and the saved target.

A copy has a `$piece` handle. The short roles `$subject`, `$selected` and `$target` identify the pieces involved in an instruction. `$ref` links shared facts in the same position, such as marks belonging to one installation. A `$subroutine` identifies a printed arrow by print and one-based number, or a named granted, replacement or variable instruction. Each encounter tracks which actual rows were broken or fired separately.

The live interpreter can use generators, callbacks and a work queue. Their names, nesting, return addresses and menu indices have no representation in v3. A different engine needs to implement the same game transactions, printed abilities and effect vocabulary. A saved position is data, so it cannot supply the rules for an unknown effect.

The version fields are independent. The database payload and the download each use version 3. The private engine image carries its own schema. The [match version](version.ts) retains the schema 4 prefix and build ID for compatibility with older saves. Only the temporary legacy reader and converter still need the schema 4 input history and answer digest.

### An update while someone is choosing

1. Restore the target state, including pending effects and the exact decision boundary. A missing rule, invalid reference or incompatible engine schema blocks live recovery. The server leaves the recording intact.
2. Open the [pending prompt](engine/effects.ts) and compare the offer with its stored 128-bit fingerprint. The fingerprint includes the acting seat, ordered semantic identities, prompt and actions including keys, targets and prices. It excludes duplicate message fields and the default decline hint. A mismatch on the same build stops recovery.
3. If the offer changed across builds on a verified position, issue fresh keys. Reject stale clicks, including bundled selections. Refreshing a prompt takes back zero moves and adds no artificial step. Each position keeps its original build ID because an off-turn setting or rewind can update the match version without replacing the position.

Future play uses the installed rules. Changing Smart timing affects future stops. Rewording prompts, moving helpers and changing how Konjin starts its encounter leave the pending bid intact. A fix to the calculation that runs after the bid takes effect when the player answers. Already paid costs and earlier logged results stay as recorded.

The contract covers game choices, transactions, effects, their operands and printed references. A routine refactor can split or inline a function without changing these facts. A previously quoted numeric value on a supported basic instruction stays in force. Changing an operand’s meaning, removing a card-specific instruction, changing a required target or reassigning a printed arrow needs a compatible reader or a migration for the affected positions. Unknown instructions fail before the server offers an answer. Check every playable rewind ancestor as well as the head.

### Checking an update

From the game directory, run `./with-bun npm run check:saves` against the checkout database, or supply `DATABASE_URL` for a restored copy. The [preflight](server/checkSaves.ts) reads small batches in read-only transactions, verifies every active ancestor and reports counts of unchanged, refreshed and blocked games. Use the candidate's release number for a numbered deployment. Exit 1 means at least one game is blocked. Exit 2 means the check could not run. This is an explicit check, separate from server startup.

Run `CHECK_CONTINUATIONS=1 BOT=hard MANUAL=1 ./with-bun bun --no-env-file fuzz.ts 20 301` to restore through the production codec at every decision and compare with uninterrupted play. Omit `BOT` and `MANUAL` for randomized choices and automatic payments.

To compare outcomes through subsequent decisions, set `REFERENCE_GAME` to a trusted prior game directory and run `./with-bun node --experimental-strip-types fuzz.ts 200 1`. This [sampler](fuzz.ts) compares both schema 4 engines’ private digests, moves, menus and views. It also replays every twentieth game with reversed menus and checks every decision. Review intentional differences and exercise both sides of a changed rule in a focused test.

### Adding rule state

- Keep lasting game data on the match or a component it owns. Use ordinary rule values and registered types. The codec preserves shared references, including a particular installation’s marks and nested effect scopes.
- Use `ask` to register an offer builder and its answer together. Use `domainQuestion` for a rule that builds a complete decision. Reopening must be safe even after changing the wording or Smart timing policy. Keep prompts, legal menus, localized messages and callbacks out of the saved facts. The [codec](server/engineState.ts) rejects presentation fields and unregistered functions.
- Delegate a final action with `return yield* action`. If further work depends on the outcome of a child effect, pass `follow` a declarative `result` or a card-specific `after` declaration and its facts. See the [card examples](engine/cards/README.md#pending-effects). [CI](tests/checkEffects.mjs) checks rule delegation and restores seeded games at every decision to compare the next answer with uninterrupted play.
- Give each answer a stable [semantic identity](engine/choices.ts) for offer checks and legacy compatibility. Retain only the choices needed by subsequent effects. When adding a field derived from the board, decide what historical fact and visibility the replay must preserve.
- Exercise the new effect across a save and restore while a choice, reaction or payment is pending. Compare the result of the next answer with uninterrupted play. See the [card audit](CARD_AUDIT.md#choices-held-across-prompts), [history checks](tests/server/playback.test.ts) and [visibility tests](tests/engine/observables.test.ts). The [frozen positions](tests/engine/recovery.test.ts) protect the old digest until conversion is complete.

## Retention

New guest solo games expire 30 days after the last move, including the initial deal or a rewind. Viewing does not extend the deadline. The server hides expired games immediately and the cleanup sweep deletes their summaries, decisions, all recording branches and linked receipts. Registration on the same site and browser claims unexpired matches in the account transaction. Their original finish times still determine replay expiry. Games predating the guest policy retain their previous deadlines.

For a registered player, a recording expires 90 days (90 × 24 hours) after the match ends. Unfinished games have no deadline. Rewinding to an unfinished position clears the deadline. Finishing again starts a fresh 90 days. Viewing, sharing and chatting never extend it. Old finished saves only had a start date. Their first cleanup pass sets a deadline 90 days ahead, allowing time to export them.

The server closes access to the recording at the deadline, including replay, log, final board, rewind and watch links. The [cleanup job](server/replayRetention.ts) runs at startup and daily. It rechecks the match under a row lock and deletes the steps and decisions on **all branches**, private decks, seed, chat and any room still attached to that match. A reused room is left alone. An unavailable or locked record can be retried on a later pass. Physical deletion may lag the deadline. Backups and downloaded files have their own lifetimes.

The match row keeps the seats, identities, start date, mode, winner, reason, turn, score, cosmetics and progression metadata, including lesson and puzzle completion and Adaptive difficulty. Expired results are still searchable in Match history. The history entry no longer opens a playable table. No change to the database schema or operator-managed cron job is required.

## Match limits and history

On public servers, each player has 2,000 recording slots, including up to 16 unfinished matches. Each multiplayer game counts once for each participant. Solo games, puzzles and lessons also use slots. An expired result takes no slot even if the cleanup job hasn't run. Reopening a finished match uses its existing slot and requires room under the unfinished-match limit.

Match history shows 30 results per page, newest start first, with the match ID breaking ties. Search and status counts apply across the entire history. Puzzles have their own library. Signing in loads recent games, open tables, rematch offers and the results needed for progression. Reopening a match refreshes progress, and a campaign briefing can look up an earlier story run separately.

The [archive reader](server/matchArchive.ts) checks the player's current row ownership and PostgreSQL row version on every request. It caches up to 8,192 seat-specific summaries per server process and fetches changed match rows in batches. The cache contains no private decks or frames. Search and sorting run on the server across that player's summaries, so cost can still grow with lifetime history. The browser receives only the requested page.

## Portable file format

Choose **Export replay** beside a finished game in Match history, or **Moves → Export replay** during playback. Select the view you want to keep. Each file contains one authorized perspective along the current branch. **Both** includes both hands and deck order. Anyone with a file can see everything it contains.

**Match history → Import replay** opens a file locally with the same board, sounds, controls and log. The recording stays in memory while open. It is never uploaded, added to account history or executed as engine inputs. Flip a Both recording to see the table from the opposite seat. A one-seat file cannot reveal the other seat’s private view. Files are editable and cannot prove a match result.

The [v3 format](protocol.ts) pairs each play with its visible result. The header stores `formatVersion`, `version`, `perspective`, `branch` and optional `cardBacks` once. Each entry in `steps` contains just `move` and `board`. The optional `reportedMove` cursor locates a reported step in admin playback.

- The first move is `opening` with a complete board. After that, [moves](engine/playbackMove.ts) describe the selected play using the actor, card references, targets, quantities, modes, prices or subroutine indexes that apply. A quoted cost can differ from what actually happened. The recorded outcome is authoritative. Opposing decisions carry only the actor and `private`. The viewer can still describe public consequences from visible events.
- [Projection](engine/playback.ts) omits prompts, offered actions, selections, shortcuts and timing controls. Pure preference changes take no step. A report or old bookmark pointing at one opens on the preceding board. Actual passes and responses still count. [The private writer](server/matchStore.ts) records one move alongside the existing outcomes, without duplicating boards or making a separate recording per viewer. Changes to the Smart policy or menu wording never require re-simulation.
- [Board changes](engine/playbackDelta.ts) apply only to the previous board on this branch and perspective. Omission means unchanged, `null` clears an optional field, and player fields update independently. Changed piles replace their arrays. `serverChanges` updates fields at existing server indexes. A topology change replaces `servers`. `logDrop` retires the oldest lines before appending `logMessages`. With `eventDrop`, the same rule applies to `events`. Without it, a supplied event array replaces the window. The reader reconstructs each position once on load for direct seeking.
- Plain and gzip downloads share the same format. Both encoded JSON and the sum of reconstructed compact boards are limited to 32 MiB. The reader validates the move schema, perspective, patch bounds and imported positions. CI checks every projected action exercised by the rules suite, compares all three perspectives to the private recordings, checks that new positions have no stored menus or input keys, and verifies both file sizes and exact board reconstruction.
- Older browsers can still request v2 snapshots or omit the version for v1. Imported v1, v2 and unversioned files export as v3. They lack authoritative input identities, so a historical caption can survive as a scoped `legacy` move. The importer preserves ambiguous steps. New moves generate localized captions from facts at playback.
- `version` identifies the recovery schema and build at the match head. A different build does not prevent playback.
- [The file reader](ui/table/importReplay.ts) accepts older exports without `formatVersion` when they match the original layout. It checks the uncompressed size and board structure before playback. Unsupported format versions, missing catalog cards and invalid board positions are rejected. Re-exporting an imported file produces validated JSON and omits unknown fields. For a future breaking change, increment the format version, add a reader that maps previous versions to the new display model, and keep a round-trip test for the previous layout.

## Upgrading stored recordings

The [backfill](server/backfillPlayback.ts) converts pre-v2 and v2 snapshots directly to v3 in one pass. Some old report branches contain a bare two-seat board. These remain watchable, and the lack of a private digest blocks conversion if such a position is needed for live play. It promotes captions in memory and writes the new frame and any updated decision metadata together. Skip the standalone v2 promotion command when upgrading to v3.

The [legacy reader](engine/promoteReplay.ts) fills missing messages from each perspective’s own text. Unknown wording survives once as an explicit `@legacy` message and may still appear in English. The compact reader rejects competing captions and checks the shape of message arguments before interpolation. Reading a saved position or importing an old file makes no persistent changes.

The reader also recognizes [historical game phrases](engine/replayPhraseMap.ts) in previously promoted recordings. It uses the action or log entry where the words appeared. For example, it can translate an old breaker price written as “2 cr” while preserving that spelling in English. For a downloaded tape with a grouped decision, the reader uses only options visible to the acting player in the preceding recorded position. In a both-seats replay, the move identifies the acting player even when the board faces the other side. An abbreviated or ambiguous choice keeps its original wording. Re-export a downloaded tape to keep the upgraded messages in the file.

When the server exports a selection or a trigger order, it preserves the whole recorded choice for viewers allowed to see it. The first action alone does not describe the move. To recover a selection from an older save, the migration checks the recorded parent digest when present, the menu generation, the ordered choices and the remaining selection limit against the acting seat’s view. It leaves the caption alone if the evidence conflicts.

### Deployment order

1. Verify a database backup. Run [the save preflight](#checking-an-update) with the candidate build and release number on a restored copy.
2. Deploy readers and writers together. During the first rollout [each new replica](server/recordingRollout.ts) marks its PostgreSQL session before taking the shared maintenance lease. New deals use v2 while any older replica holds that lease. After the last old session drains, new deals use v3. Standalone play holds an exclusive lease and starts new games in v3.
3. Existing matches keep their original writer until conversion commits for the whole match. This keeps every branch on one format. The server does no bulk work at startup. Apply refuses to run while an older replica holds the shared lease.
4. After the first v3 write, roll back only to an image that understands these positions and their pending effects. Returning to a pre-v3 binary requires restoring a compatible backup and loses later play. Older browser RPCs remain independent.

### Running the one-time conversion

Use the deployed game directory, schema migration 10 or later, an explicit `DATABASE_URL` and a verified backup. Use the deployed release number. Run the preview, review the counts, then apply and verify.

```sh
bun --no-env-file --no-install server/backfillPlayback.ts --dry-run
bun --no-env-file --no-install server/backfillPlayback.ts --apply
bun --no-env-file --no-install server/backfillPlayback.ts --dry-run
```

The [backfill](server/backfillPlayback.ts) reads a consistent snapshot of one match, including retained report branches. The [historical adapter](server/historicalMove.ts) reconstructs each move using the original actor’s offer and input. The converter preserves each recorded perspective, including historical calculated values, and runs each available legacy input at most once to recover pending rules. Each legacy move starts from the restored parent, including at a fork. This exercises the saved effects through the next recorded answer. Before writing, the tool checks the reconstructed facts, hash, original offer fingerprint, move and recovery metadata. For a playable position it reopens the engine, compares the private digest and offer with the legacy execution, and re-encodes the full resolution, action and response baseline against the same recorded boards. The round trip must preserve the choice, all interrupted transactions and ordered effects, including the controller and visibility of each active source. Repeat runs reopen and re-encode every position on the active branch, including rewind targets. There is no compatibility reader for earlier undeployed v3 drafts.

- An unfinished match needs recoverable effects at every retained position on its active path. If any of them fails, the entire match stays on the old format. Abandoned Heist raids are exempt from the live requirement.
- Finished games and inactive branches can contain playback-only positions when their old inputs or rules are unavailable. The viewer can still watch those positions. Continuing play requires an eligible rewind target with verified rule state. A terminal result itself needs no pending effects.
- Mixed formats within a match, broken ancestry, malformed data and a failed round trip are errors. Already converted matches are checked and left untouched. Pruned steps stay empty.

Planning releases the snapshot before processing the match. Apply takes the [recording maintenance lock](server/recordingMaintenance.ts), locks the match and rechecks the match, step and decision row versions. It updates each retained legacy step once in batches of 64 within one transaction per match. It clears `steps.key` and redundant indexed labels, preserving the structured move, any extra [decision detail](server/decisionCaptions.ts), branch links, report pins and AI memory. A busy or changed match is skipped in full. Restart the command after interruption.

| Report field | Meaning |
| --- | --- |
| `scanned`, `needsBackfill`, `updated` | Retained positions examined, planned for conversion and committed |
| `busy` | Positions skipped because the match was locked or changed during apply |
| `invalid` | Matches that failed validation or could not be safely converted |
| `playbackOnly` | Nonterminal positions retained without resumable effects, including previously converted ones |
| `legacy`, `masked` | Moves retaining historical wording or lacking a safe description. These counts concern the move caption. |
| `plannedByteChange` | Net change to compressed frames, keys and cleared labels before database overhead |

A nonzero `busy` or `invalid` count sets exit status 1. Retry busy matches and investigate invalid ones. Review `playbackOnly` before applying, especially for games whose players may want to rewind. A clean final preview has zero `needsBackfill`, `busy` and `invalid`. Run the save preflight again to verify ongoing games.

### Retiring the legacy path

After all databases pass and deployment and rollback builds can read and write v3, retire the rollout bridge, old database readers and writer, input replay for recovery, historical adapter and conversion commands together. Keep a compatible migration image for older backups. Preserve support for the stored playback-only positions, pruned captions, legacy move messages, older client RPCs, imported files and bookmarked move indexes. Those formats have independent lifetimes.

## Compression

Each v3 payload has a three-byte prefix (`T7` and version 3) and a level-6 DEFLATE stream. Each change identifies its base revision, which must match the row’s parent. Only the opening omits this field. Legacy independent level-1 and level-6 streams remain readable. The older compactor below handles retention, AI checkpoints and legacy compression independently of the v3 conversion.

To compact an existing database, initialize migration 10 and use the matching or newer release image with its runtime `DATABASE_URL`. Older compactors can discard reported boards. Run `bun --no-env-file --no-install server/compactRecordings.ts --dry-run` to measure eligible recordings. After verifying a recovery backup, run the same command with `--apply`, then repeat the dry run to check for remaining work. Use a release whose live and rollback versions both understand `decisions.memory_rev`.

The tool preserves the exact decoded bytes of every position on the current replay path and retains reported branches. It stores repeated AI checkpoints once, keeps revision links and captions on discarded branches, and clears the discarded payloads as an ordinary rewind would. Each match commits separately, so an interrupted pass can be rerun. PostgreSQL can reuse freed space after vacuum. The database and volume size counters may stay above the size of the live records.

Browsers with native gzip decoding request `compression: 'gzip'`. After checking access, filtering the whole active path and closing the read transaction, the server compresses that perspective in one gzip stream at level 3. The JSON reply value is `{encoding: 'gzip', data: <base64>}`. A single stream can reuse repeated board data across positions. WebSocket compression remains off. Requests without gzip support, older servers and replies that would grow use the original JSON value.

The server checks the 32 MiB limit before compression. [The browser](ui/table/replayFile.ts) also limits the expanded stream and keeps the gzip bytes for current replies. An older reply upgraded in memory exports as JSON so its new messages are included. **Moves → Export replay** can save those bytes as `.json.gz` or write the decoded `.json`. Plain replies offer JSON only. Gzip provides no encryption. Both downloads contain the same private information.

## Decision

Keep recorded outcomes, their visibility and the private state needed to resume playable positions during the retention window. Use the installed card catalog for text, art and rulings. Do not archive old catalogs or images. The server reconstructs a position from the opening or a cached ancestor and the intervening changes. The browser expands a downloaded sequence once before seeking.

If an operation paid out five credits in the recording and now pays four, the replay still shows the five-credit gain and recorded balance. Inspecting the card shows today's wording. That mismatch is acceptable. Never simulate a past move to reconcile the two.

Keep canonical card IDs stable across renames, errata and format rotation. Removing an ID entirely is a separate compatibility risk. Some [change summaries](ui/table/changeSummary.ts) and [animations](ui/table/installMotion.ts) assume a lookup succeeds. Before removing IDs, support a generic unavailable-card display and skip effects that require the missing metadata. Preserve recorded captions, outcomes and privacy. A hidden card must still appear hidden.

When changing required fields in the recorded views, adapt old records on read and test playback against a prior recording.

Identity feedback is optional. Source IDs on resource receipts and install events identify a public ability. A silent `recover` event names the source and destination seat without including a card name or a hand handle. The player's `identityAbility` descriptor supplies costs and once-per-turn status for the owner’s live controls. Older recordings lacking these fields still play with their existing receipts. The viewer does not infer a missing source from the prose, and live recovery checks the restored decision against its stored fingerprint.

Visible card faces can include `turnLimits` and `runLimits`. Each list records the ability labels and spent states at that step, including partial use on cards with multiple limits. Older recordings omit the markers. Replay never reconstructs usage from current card text or from the preceding frame.

## When to revisit storage

The complete requested perspective must fit within 32 MiB of uncompressed RPC data. If long matches hit this limit, serve independently readable pages of full positions with a bound on decoded bytes. Compression alone won't change the limit.

If paging is introduced, follow the active parent path and filter for the authorized seat before compression. Bind each page to the match, head, branch and perspective. Recheck completion and permission on every request. Discard cached pages on a seat change or rewind. Keep the previous position in memory for animation across page boundaries.

### PostgreSQL storage

The [CI fixture](tests/server/playback.test.ts) uses a PostgreSQL trigger to count every insert and update, including transient row versions. It requires one insert per decision, zero ordinary rewrites, null input keys and a single opening state. It compares logical bytes written and retained `pg_column_size` values for `frame` and `key` against an independent v2 recording. Both totals must stay below half the v2 baseline. These measurements exclude other tables and columns, indexes, WAL and physical disk overhead.

The same fixture compares restored prompts and recorded views with an uninterrupted game. Two clients alternate writes to check that a one-move handoff reads just the head on each replica. Larger gaps and cold restores must fetch each missing position only once. [Migration checks](tests/server/backfillPlayback.test.ts) cover locks, stale snapshots, reported forks, pruned steps, repeat runs and rollback.

### Portable file sizes

Hard AI played both starter decks with seed `playback-size`. The 288 plays plus the opening board reconstructed identically in all three views. Byte counts include the full download envelope, before base64, using Node gzip at its default level for both formats. This measures one match. The server uses level 3 for interactive requests.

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
