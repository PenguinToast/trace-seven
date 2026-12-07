# Watching a recorded match after a game update

## What ships today

A completed match is watchable from its recording without simulating the game. A playable save has a stricter requirement. The engine must be able to reconstruct the decision it was waiting on, including private information and automatic timing choices.

New finished views carry an optional `winCondition` code alongside the recorded `reason` caption. Playback keeps the original wording. Progression and match controls use the code, and [the result reader](outcomes.ts) recognizes captions from older recordings. Resource receipts identify a single source card only when the viewer can already see its name. Older receipts without this ID remain separate from card destinations. The log stores structured events. The browser renders them in the selected language. A spelling flag preserves historical English variants when needed.

| Layer | Contents | Used for |
| --- | --- | --- |
| PostgreSQL `matches.data` | Seats, decks, seed, scenario, current head and branch, result, recovery build ID, sharing grants and replay links | Finding a match, authorizing access and setting up recovery |
| `steps.frame` | One recorded move, build, digest when available and reversibility. The opening board or changes from the actual parent for each available perspective, plus a private offer fingerprint for unfinished positions. | Playback, inspection, rewind and verification |
| `steps.key`, `decisions` | Wire key, semantic input, selected targets, timing route and the original parent digest where available, plus the structured decision in the move, turn, phase and AI checkpoint | Rebuilding the suspended engine, undo and descriptions |
| Replay RPC and download | Plain or gzipped version 3 JSON with one authorized perspective, an opening board and a sequence of moves and board changes | Read-only playback without a rules engine or the original action menus |

The optional `cardBacks` object contains the public design names for `corp` and `runner` from the match seats. Every perspective uses the same pair. The server stores no images or per-card cosmetic data. A missing or unknown design displays as Classic.

[The writer](server/matchStore.ts) inserts the final [v3 payload](server/boardStorage.ts) once at each decision boundary, including the opening deal and any position waiting for input. An automatic sequence can resolve inside one step. Accepting the next move leaves the previous row untouched. The engine holds the live menu in memory. Each nonterminal position records a 128-bit fingerprint of the acting seat, ordered private choices, prompt and actions including keys, prices and targets. It excludes duplicate message fields and the default decline hint. A completed position needs no fingerprint.

Revision zero contains the opening board. Every later revision records a move and the changes from its actual parent, including the first move after a rewind, a restart or a legacy save. Corp, Runner, omniscient and spectator changes stay separate. Closing spectator access drops that view and leaves the other views on their existing chains. No step stores menus, prompt wording, selected controls or response settings.

**Replica handoffs** · A replica keeps the latest reconstructed board with the verified engine in a cache of up to 64 recent games. A peer one move behind uses the head row to advance both. If it misses several moves, one query follows the missing parent links and fetches each private input and board change together. Rollback and branch changes discard the affected engine and its board.

**Cold reads** · A fresh replica follows the active branch back to the deal once. It replays the inputs to restore the rules program and applies the recorded changes to recover the exact board for the next write. Even a compatible new build can display different facts. The next delta must use the board that was actually recorded. A cold seek also costs a walk from the opening, but requires no rules engine. Sequential exports and logs carry the preceding board across query batches. An open log keeps its last board for incremental reads. None of these caches needs to survive a process restart.

AI recovery checkpoints are separate. If the checkpoint is identical to the parent's, `decisions.memory_rev` points directly to the full checkpoint on that branch. A waiting player can change timing and funding preferences without another board. The server keeps the latest values privately until the next input or rewind. [The transcript](engine/transcript.ts) keeps a rolling log plus the whole latest decision. The viewer animates adjacent positions using events and board changes. Exact timing, gestures and intermediate boards inside automatic sequences are absent.

[The reader](server/history.ts) follows parent revisions back from the head. Once the rewind target has been reconstructed successfully, the same transaction clears discarded AI checkpoints and, for unreported steps, the board payloads and semantic inputs above it. Parent links and decision captions remain. Replay indexes are contiguous. Database revisions can have gaps. The server masks private choices and central access handles. A download contains the chosen plays visible to that viewer. The seed, live actions, timing preferences, AI memory and recovery inputs stay on the server.

[Submitting a linked report](server/bugReports.ts) marks the recorded path through the captured head with `steps.reported`. This keeps the frames and their decisions available through a later rewind without copying them or extending recording retention. [Admin playback](server/adminPlayback.ts) follows that line and maps the reported revision to a zero-based `reportedMove` in the omniscient replay. If the game continues on the same branch, later moves are available too. Older boards already discarded before submission or migration cannot be restored this way. The usual expiry, full-information frame and size requirements still apply.

**Approach & pass** and **Rez & pass** each take one revision. The server checks the chosen action and records whether its follow-up was passed immediately. Only the acting player sees the shortcut in the decision caption.

If the Corp has priority between ice, the Runner’s input can carry a private fingerprint of the intended approach. It covers the destination, ice copy and rez state, position, paid choices and prices. Labels and display order can change. A plain Corp pass checks the fingerprint and the Runner’s current timing preferences. A match consumes the Runner’s pass in that same Corp revision and closes free Undo. A Corp play clears the instruction.

Recovery restores the recorded fingerprint and pass outcome. An interruption recorded without a fingerprint still expires. The fingerprint contributes to the private state digest while pending, and a completed pass contributes its own semantic choice. Neither the fingerprint nor the timing route appears in exported views.

**Keep my pass** records a private fingerprint with the original pass for that seat and turn owner. The timing route records whether it applied at each later start. Replaying an old decision follows its recorded route, including the earlier install and purge behavior. Cancelling a kept pass is private, costs no revision and takes effect with the next input. Either seat can cancel on the same board.

**Plan next action** sends a normal pass. The server keeps the selection in the live match while the other seat decides. A second consecutive pass checks the same card, mode, price and destinations before recording a separate ordinary action. An intervening play, including a prepared response, clears the plan. Cancelling leaves the pass in place. Rewind drops the pending action, even when it returns to the waiting board. A recorded move never needs the planned button key. Spectators and replay files omit both shortcuts’ controls and private choices.

A multiplayer **Respond** takes a revision and closes free Undo. A direct response is bound to the current decision, card copy, mode, target and price. Its caption omits the selection. When the waiting player responds first on a combined Smart menu, the timing route records the active player’s automatic pass. Replay follows that route, including a recorded stop if a game was already waiting for the active player. An intervening play at such a stop clears the selection and lets the responder choose again.

**Prepare** is private to the waiting seat. Selecting, replacing or cancelling a response updates the same revision, without notifying the opponent or changing free Undo. Only the final setting accompanies the next input. The engine records a rule choice and a fingerprint of the offered plays, prices and destination. The live button key, display order and captions do not decide whether a play repeats on recovery.

A preparation can survive a plain handoff or a pending cost or target prompt. The pending instruction contributes to the private recovery digest. The recording includes the timing decision and, for an automatic play or pass, the semantic answer. A fulfilled play or pass closes free Undo. A prepared pause protects the same hidden information as **Pause next**. Rewinding cancels any plan on the restored branch, including one originally prepared at the target position. Spectators and exported replay views omit both the menu and the selection.

### Access after a game

At a multiplayer finish, [the writer](server/matchStore.ts) reads each registered player’s **Share my replay view with my opponent** setting. It defaults to on. Each grant lets the opponent watch and export that seat’s private view. Two grants also unlock **Both**, including both deck orders. Changing the setting affects future finishes only. A player who opted out can grant access from an individual result. A pending request from an older version still requires agreement.

A private bookmark such as `/match/<id>/replay?step=27&view=runner` requires seat access. [Share replay](ui/table/ShareReplay.tsx) creates a separate `/replay/<id>?step=27#key=<secret>` link. The move selects the starting position in the full recording. It uses the contiguous playback index, with 0 for the opening deal. The server resolves an older `move=27` link against its original branch index after checking access. The browser then writes the corresponding `step` address. The mapping travels separately from the file. The server chooses the perspective from the [stored link](server/replayLinks.ts). A multiplayer player can publish only their own seat, even with both grants. A solo player can publish any available perspective. Heist prep stays Runner-only.

Each player has one link per game. Any signed-in player with it can watch and download the replay. The owner can also allow guests. Replacing or revoking the link invalidates all its move URLs. Access ends at recording expiry or when a solo rewind discards the branch. Multiplayer rewind closes permanently once either seat shares a view or creates a link. Recipients keep any recording already loaded or downloaded.

The live match stores the seat and earliest eligible parent for an instant rewind. Each decision either extends that seat’s window, starts a new one for the other seat or closes it when information is revealed. The server checks the selected parent against the active branch. Reversing an opponent’s response by agreement or seeing them undo it cannot reopen your earlier window. The multiplayer notice contains only the initiating side, number of decisions, restored turn and branch. Neither the window nor the notice is part of an exported replay.

## Resuming a live match

[Recovery](server/recording.ts) replays [semantic inputs and timing decisions](engine/replay.ts) from the original deal or a verified live engine in memory. That rebuilds the suspended rules program. An exported replay only needs the recorded views.

Schema 4 keeps one private SHA-256 digest per decision. It covers the board, hidden zones, random cursor and a running hash of the answers actually consumed by the rules. For example, two different bids or two different orders of the same discards may leave identical boards until the next prompt. The [engine](engine/match.ts) records the semantic selections as the generator advances, including forced selections, automatic ordering, plans that bypass a prompt and random draws. It keeps a constant-size hash in memory. The existing semantic move log remains the only input transcript.

Each move carries the digest of its parent. A [build change](version.ts) checks the full active branch using the semantic inputs and these digests. The final recovery check uses the digest and offer fingerprint at the head. A same-build restart replays the inputs and verifies the last digest. After a rewind, the target remains archived so an existing report can still follow its original branch. The server verifies the private state and regenerates the live controls before accepting input.

Live recovery requires a schema 4 digest at every position, including rewind targets. Presentation changes such as adding a response button never enter that digest. A request a player actually made does. Closed Heist raids can still play back their recorded views without a digest.

The one-time converters have been retired. A converted input may specify an original selection sequence for recycling, Archives access or Curupira. The engine reads that instruction directly and applies it only to the recorded move. It also accepts the stored ice install choice on converted moves. The rules no longer need to infer any of these choices from old captions or compare two rendered boards.

### An update while someone is choosing

1. Replay accepted inputs and verify the resulting state. An illegal move, changed timing route or divergent digest stops recovery at that revision. Keep the recording intact and leave any rewind subject to the usual disclosure and consent rules.
2. Compare the regenerated offer against its fingerprint. A match preserves the published keys across restarts and builds. A mismatch on the same build stops recovery.
3. On an older verified board, any changed choice, order, wording or price causes the engine to issue fresh keys. Reject stale clicks, including bundled selections. This takes back zero moves and adds no artificial step. Each position keeps its original build ID because an off-turn setting or rewind can update the match version without replacing the board. Until conversion, the v2 reader can also restore a saved menu’s original order.

Play continues under the installed rules. Replaying the same choices cannot prove that changed code will compute the same future effect. A silent change to a value held only in a generator can escape verification until its consequence appears. Preserving every old behavior would require retaining and running historical rules. The current design keeps one rules engine and tests changes across the prompts they affect. Finished playback always uses the original authorized views.

### Checking an update

From the game directory, run `./with-bun npm run check:saves` against the checkout database, or supply `DATABASE_URL` for a restored copy. The [preflight](server/checkSaves.ts) reads small batches in read-only transactions, verifies every active ancestor and reports counts of unchanged, refreshed and blocked games. Use the candidate's release number for a numbered deployment. Exit 1 means at least one game is blocked. Exit 2 means the check could not run. This is an explicit check, separate from server startup.

To compare outcomes through subsequent decisions, set `REFERENCE_GAME` to a trusted prior game directory and run `./with-bun node --experimental-strip-types fuzz.ts 200 1`. This [sampler](fuzz.ts) compares both schema 4 engines’ private digests, moves, menus and views. It also replays every twentieth game with reversed menus and checks every decision. Review intentional differences and exercise both sides of a changed rule in a focused test.

### Adding rule state

- Keep lasting mutable data on the match or a component it owns. The [digest](engine/recovery.ts) includes enumerable data by default, including TypeScript-private fields. Keep optional inactive state undefined when it has no effect.
- A short-lived selection can stay local to its effect. Give each answer a stable [semantic identity](engine/choices.ts). The engine captures it once for every card, including through nested prompts. Pending secret bids are part of the private digest.
- Keep presentation in projections. TypeScript checks new structured decision fields. Card definitions use stable IDs. Key order is canonical, deck and payment order matter, and past installations stay distinct from live ones.
- The [frozen positions](tests/engine/recovery.test.ts) protect the schema 4 digest. Investigate a failure before changing expected bytes. Plan a conversion before changing that representation. See the [card audit](CARD_AUDIT.md#choices-held-across-prompts) and [database regressions](tests/server/concurrentMatches.test.ts).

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
- Plain and gzip downloads share the same format. Both encoded JSON and the sum of reconstructed compact boards are limited to 32 MiB. The reader validates the move schema, perspective, patch bounds and imported positions. CI checks every projected action exercised by the rules suite, compares all three perspectives to the private recordings, checks that archived menus are absent, removes recovery keys, and checks both file sizes and exact board reconstruction.
- Older browsers can still request v2 snapshots or omit the version for v1. Imported v1, v2 and unversioned files export as v3. They lack authoritative input identities, so a historical caption can survive as a scoped `legacy` move. The importer preserves ambiguous steps. New moves generate localized captions from facts at playback.
- `version` identifies the recovery schema and build at the match head. A different build does not prevent playback.
- [The file reader](ui/table/importReplay.ts) accepts older exports without `formatVersion` when they match the original layout. It checks the uncompressed size and board structure before playback. Unsupported format versions, missing catalog cards and invalid board positions are rejected. Re-exporting an imported file produces validated JSON and omits unknown fields. For a future breaking change, increment the format version, add a reader that maps previous versions to the new display model, and keep a round-trip test for the previous layout.

## Upgrading stored recordings

The [backfill](server/backfillPlayback.ts) converts pre-v2 and v2 snapshots directly to v3 in one pass. It promotes captions in memory and writes the new frame and any updated decision metadata together. Skip the standalone v2 promotion command when upgrading to v3.

The [legacy reader](engine/promoteReplay.ts) fills missing messages from each perspective’s own text. Unknown wording survives once as an explicit `@legacy` message and may still appear in English. The compact reader rejects competing captions and checks the shape of message arguments before interpolation. Reading a saved position or importing an old file makes no persistent changes.

The reader also recognizes [historical game phrases](engine/replayPhraseMap.ts) in previously promoted recordings. It uses the action or log entry where the words appeared. For example, it can translate an old breaker price written as “2 cr” while preserving that spelling in English. For a downloaded tape with a grouped decision, the reader uses only options visible to the acting player in the preceding recorded position. In a both-seats replay, the move identifies the acting player even when the board faces the other side. An abbreviated or ambiguous choice keeps its original wording. Re-export a downloaded tape to keep the upgraded messages in the file.

When the server exports a selection or a trigger order, it preserves the whole recorded choice for viewers allowed to see it. The first action alone does not describe the move. To recover a selection from an older save, the migration checks the recorded parent digest when present, the menu generation, the ordered choices and the remaining selection limit against the acting seat’s view. It leaves the caption alone if the evidence conflicts.

**Deployment order** · Verify a backup before rollout. Deploy the v3-capable servers first. During the first rolling update, [each new replica](server/recordingRollout.ts) marks its PostgreSQL session before taking its shared maintenance lease. While any old replica holds that lease, new replicas continue writing v2. Once the old sessions drain, each new replica switches to v3 on its next write. Standalone games have an exclusive lease and start with v3. The new reader handles mixed histories. No startup job rewrites old games.

**Rollback** · After the first v3 write, only deploy builds with a v3 reader and writer. An older binary cannot decode these rows. Returning to it requires restoring a compatible backup and loses later play. Older browsers can still use the compatibility replies. Private engine recovery stays at schema 4.

Wait for all older replicas to drain. Apply refuses to run while an older session holds the shared lease. Before conversion, [the historical adapter](server/historicalMove.ts) can recover moves on read from the recorded actor’s original offer and private input. It never guesses from another seat’s view.

Use the deployed game directory with schema migration 10 or later, an explicit `DATABASE_URL` and a verified backup. Review the dry run before applying.

```sh
bun --no-env-file --no-install server/backfillPlayback.ts --dry-run
bun --no-env-file --no-install server/backfillPlayback.ts --apply
bun --no-env-file --no-install server/backfillPlayback.ts --dry-run
```

The job reads a consistent snapshot of one match, including reported branches. It uses each original parent offer to reconstruct the move before discarding controls. It expands a shared prefix once, releases each board after its last retained child and writes only deltas after the deal. A v3 move made during rollout can already reference a legacy parent. The live writer and converter pack that parent identically. It verifies the reconstructed boards, reversibility, build, recovery digest and offer fingerprint, including at a live head. Pruned steps stay empty. Each retained legacy step receives one update. Existing v3 steps receive none. A supported decision keeps one structured caption, and the transaction clears its redundant indexed label. Retired inputs keep their sole indexed caption. Private answer bytes, AI memory and parent links survive.

Planning runs outside the transaction after the snapshot. Apply takes the recording maintenance lock, locks the match and checks the match, retained step and decision row versions again. It writes batches of 64 in a single transaction per match. A busy or changed match is skipped in full. Restart the command after interruption. `plannedByteChange` counts compressed frames, keys and cleared labels before database overhead. `legacy` counts moves that retain a historical caption and `masked` counts decisions without a safe description. Both remain playable.

A clean final dry run has zero `needsBackfill`, `busy` and `invalid`. Retry busy matches and investigate invalid data. After every database passes and every deployment and rollback build writes v3, remove the rollout bridge, v1/v2 database reader, historical adapter, backfill and promotion commands together. Keep the preference check used by report cursors. Old browser RPCs, imported files, bookmarks and migrated `legacy` moves have independent lifetimes.

## Compression

Each v3 payload has a three-byte prefix (`T7` and version 3) and a level-6 DEFLATE stream. Each change identifies its base revision, which must match the row’s parent. Only the opening omits this field. Legacy independent level-1 and level-6 streams remain readable. The older compactor below handles retention, AI checkpoints and legacy compression independently of the v3 conversion.

To compact an existing database, initialize migration 10 and use the matching or newer release image with its runtime `DATABASE_URL`. Older compactors can discard reported boards. Run `bun --no-env-file --no-install server/compactRecordings.ts --dry-run` to measure eligible recordings. After verifying a recovery backup, run the same command with `--apply`, then repeat the dry run to check for remaining work. Use a release whose live and rollback versions both understand `decisions.memory_rev`.

The tool preserves the exact decoded bytes of every position on the current replay path and retains reported branches. It stores repeated AI checkpoints once, keeps revision links and captions on discarded branches, and clears the discarded payloads as an ordinary rewind would. Each match commits separately, so an interrupted pass can be rerun. PostgreSQL can reuse freed space after vacuum. The database and volume size counters may stay above the size of the live records.

Browsers with native gzip decoding request `compression: 'gzip'`. After checking access, filtering the whole active path and closing the read transaction, the server compresses that perspective in one gzip stream at level 3. The JSON reply value is `{encoding: 'gzip', data: <base64>}`. A single stream can reuse repeated board data across positions. WebSocket compression remains off. Requests without gzip support, older servers and replies that would grow use the original JSON value.

The server checks the 32 MiB limit before compression. [The browser](ui/table/replayFile.ts) also limits the expanded stream and keeps the gzip bytes for current replies. An older reply upgraded in memory exports as JSON so its new messages are included. **Moves → Export replay** can save those bytes as `.json.gz` or write the decoded `.json`. Plain replies offer JSON only. Gzip provides no encryption. Both downloads contain the same private information.

## Decision

Keep recorded outcomes, visible events and private recovery inputs during the retention window. Use the installed card catalog for text, art and rulings. Do not archive old catalogs or images. The server reconstructs a position from the opening or a cached ancestor and the intervening changes. The browser expands a downloaded sequence once before seeking.

If an operation paid out five credits in the recording and now pays four, the replay still shows the five-credit gain and recorded balance. Inspecting the card shows today's wording. That mismatch is acceptable. Never simulate a past move to reconcile the two.

Keep canonical card IDs stable across renames, errata and format rotation. Removing an ID entirely is a separate compatibility risk. Some [change summaries](ui/table/changeSummary.ts) and [animations](ui/table/installMotion.ts) assume a lookup succeeds. Before removing IDs, support a generic unavailable-card display and skip effects that require the missing metadata. Preserve recorded captions, outcomes and privacy. A hidden card must still appear hidden.

The match-level version combines recovery schema 4 and a build ID. It can change after a compatible move or rewind. Earlier snapshots remain intact. When changing required fields in the recorded views, adapt old records on read and test playback against a prior recording.

Identity feedback is optional. Source IDs on resource receipts and install events identify a public ability. A silent `recover` event names the source and destination seat without including a card name or a hand handle. The player's `identityAbility` descriptor supplies costs and once-per-turn status for the owner’s live controls. Older recordings lacking these fields still play with their existing receipts. The viewer does not infer a missing source from the prose, and recovery checks continue to compare balances, cards and legal moves.

Visible card faces can include `turnLimits` and `runLimits`. Each list records the ability labels and spent states at that step, including partial use on cards with multiple limits. Older recordings omit the markers. Replay never reconstructs usage from current card text or from the preceding frame.

## When to revisit storage

The complete requested perspective must fit within 32 MiB of uncompressed RPC data. If long matches hit this limit, serve independently readable pages of full positions with a bound on decoded bytes. Compression alone won't change the limit.

If paging is introduced, follow the active parent path and filter for the authorized seat before compression. Bind each page to the match, head, branch and perspective. Recheck completion and permission on every request. Discard cached pages on a seat change or rewind. Keep the previous position in memory for animation across page boundaries.

### PostgreSQL storage

We replayed the same 288 moves from a starter-deck game with seed `playback-size` in disposable PostgreSQL databases. The first two measurements used earlier development builds. A trigger counted every write to `steps` and summed the logical bytes of `frame` and `key` on each new row version. The last column uses `pg_column_size` on the retained values.

| Writer | Inserts | Updates | Bytes written | Bytes retained |
| --- | ---: | ---: | ---: | ---: |
| Interim v3, replacing each live offer | 289 | 288 | 1,410,260 | 355,970 |
| Direct v3, periodic boards | 289 | 0 | 341,335 | 343,461 |
| Direct v3, opening and deltas | 289 | 0 | 319,751 | 321,776 |

The opening and deltas reduced logical payload traffic by 77% compared with replacing pending offers. The [CI fixture](tests/server/playback.test.ts) inspects each position before the next move, counts row events and requires both written and retained bytes to be less than half those of a full v2 recording including private inputs. These measurements exclude other columns and tables, indexes, WAL and physical disk overhead.

With two PostgreSQL clients alternating 64 writes and reading each peer update, the old handoff path fetched 1,055 extra board rows in 63 recursive queries. Advancing the cached board on receipt eliminated all 63 queries. The writer and the receiving replica each read one head row per move in this test. These counts cover `steps` reads, excluding other match and session data.

An earlier experiment encoded the same 289 positions at different checkpoint intervals and timed 96 individual seeks per interval in a warm local database. These numbers describe this workload only.

| Positions per checkpoint | Retained kB | 95th percentile seek |
| ---: | ---: | ---: |
| 8 | 404 | 1.51 ms |
| 16 | 364 | 1.73 ms |
| 32 | 344 | 2.29 ms |
| 64 | 333 | 2.90 ms |
| 128 | 328 | 4.93 ms |
| Opening only | 324 | 9.98 ms |

The opening-only design trades slower uncached seeks for smaller writes and a single durable representation. In a separate local Bun run at move 256, the median playable resume took 22.4 ms with an empty replica cache and 0.54 ms with a warm one. Both used a warm PostgreSQL database. A board alone cannot resume a suspended card effect.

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
