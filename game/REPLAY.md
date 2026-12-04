# Watching a recorded match after a game update

## What ships today

A completed match is watchable from its recording without simulating the game. A playable save has a stricter requirement. The engine must be able to reconstruct the decision it was waiting on, including private information and automatic timing choices.

New finished views carry an optional `winCondition` code alongside the recorded `reason` caption. Playback keeps the original wording. Progression and match controls use the code, and [the result reader](outcomes.ts) recognizes captions from older recordings. Resource receipts identify a single source card only when the viewer can already see its name. Older receipts without this ID remain separate from card destinations. The public event log retains its line format. [Log helpers](logEvents.ts) write and recognize its turn dividers.

| Layer | Contents | Used for |
| --- | --- | --- |
| PostgreSQL `matches.data` | Seats, decks, seed, scenario, current head and branch, result, recovery build ID, sharing grants and replay links | Finding a match, authorizing access and setting up recovery |
| `steps.frame` | Independently DEFLATE-compressed JSON containing the full Corp, Runner, available omniscient and optional spectator views, reversibility, a private pending menu, the writing build and the engine state digest | Display and verification at the opening and after each accepted input |
| `steps.key`, `decisions` | Wire key, semantic input, selected targets, timing route and the original parent digest where available, plus the turn, phase, caption and AI checkpoint | Rebuilding the suspended engine, undo and descriptions |
| Replay RPC and download | Gzipped or plain JSON containing `{formatVersion, version, perspective, branch, views, decisions, cardBacks}`. Index 0 is the opening position. Each later caption describes the transition to the view at the same index. | Read-only playback from one authorized perspective |

The optional `cardBacks` object contains the public design names for `corp` and `runner` from the match seats. Every perspective uses the same pair. The server stores no images or per-card cosmetic data. A missing or unknown design displays as Classic.

[The writer](server/matchStore.ts) stores outcomes at decision boundaries. Automatic effects can resolve together within a step. New positions use DEFLATE level 6 and older frames decode unchanged. If an AI checkpoint is identical to the parent’s, `decisions.memory_rev` points directly to the full checkpoint on the same branch. A restart and rewind never have to follow a chain of references. A multiplayer seat waiting for the other player can change timing and funding preferences without recording another board. The server keeps only the latest values for that seat, includes them privately in its live view, and applies them with the next input. An intervening rewind discards the pending changes. [Views](types.ts) include card locations, counters, subroutines, resources, run state, prompts, actions and visible events. [The transcript](engine/transcript.ts) keeps a rolling log plus the whole latest decision on current recordings. The player animates adjacent frames using recorded events and differences. Exact original timing, hover gestures and every intermediate board inside an automatic sequence aren't recorded.

[The reader](server/history.ts) follows parent revisions back from the head. Once the rewind target has been reconstructed successfully, the same transaction clears discarded board payloads, semantic inputs and AI checkpoints above it. Parent links and decision captions remain so a bug report opened before a rewind can still identify the move. An older discarded branch may retain its payload until a subsequent rewind or recording expiry. Replay indexes are contiguous. Database revisions can have gaps. The server masks private choices and central access handles. A downloaded perspective includes its visible actions, but excludes the seed, private menu identities, AI memory and semantic recovery inputs.

### Access after a game

At a multiplayer finish, [the writer](server/matchStore.ts) reads each registered player’s **Share my replay view with my opponent** setting. It defaults to on. Each grant lets the opponent watch and export that seat’s private view. Two grants also unlock **Both**, including both deck orders. Changing the setting affects future finishes only. A player who opted out can grant access from an individual result. A pending request from an older version still requires agreement.

A private bookmark such as `/match/<id>/replay?move=27&view=runner` requires seat access. [Share replay](ui/table/ShareReplay.tsx) creates a separate `/replay/<id>?move=27#key=<secret>` link. The move selects the starting position in the full recording. It uses the contiguous playback index, with 0 for the opening deal. The server chooses the perspective from the [stored link](server/replayLinks.ts). A multiplayer player can publish only their own seat, even with both grants. A solo player can publish any available perspective. Heist prep stays Runner-only.

Each player has one link per game. Any signed-in player with it can watch and download the replay. The owner can also allow guests. Replacing or revoking the link invalidates all its move URLs. Access ends at recording expiry or when a solo rewind discards the branch. Multiplayer rewind closes permanently once either seat shares a view or creates a link. Recipients keep any recording already loaded or downloaded.

The live match stores the seat and earliest eligible parent for an instant rewind. Each decision either extends that seat’s window, starts a new one for the other seat or closes it when information is revealed. The server checks the selected parent against the active branch. Reversing an opponent’s response by agreement or seeing them undo it cannot reopen your earlier window. The multiplayer notice contains only the initiating side, number of decisions, restored turn and branch. Neither the window nor the notice is part of an exported replay.

## Resuming a live match

[Recovery](server/recording.ts) replays [semantic inputs and timing decisions](engine/replay.ts) from the original deal or a verified checkpoint. That rebuilds the suspended rules program. An exported replay only needs the recorded views.

Schema 4 keeps one private SHA-256 digest per decision. It covers the board, hidden zones, random cursor and a running hash of the answers actually consumed by the rules. For example, two different bids or two different orders of the same discards may leave identical boards until the next prompt. The [engine](engine/match.ts) records the semantic selections as the generator advances, including forced selections, automatic ordering, plans that bypass a prompt and random draws. It keeps a constant-size hash in memory. The existing semantic move log remains the only input transcript.

The next move copies its parent's original digest. A [build change](version.ts) checks the entire active branch while loading only the last board and any older positions without digests. A same-build restart verifies the last position. Schema 3 digests keep their original verifier. Earlier steps keep their view and menu checks. A rewind can reach any of these formats. Recovery never creates missing evidence from the new rules.

When an older match resumes, its next accepted move writes a current digest. The original positions stay byte-for-byte intact. For example, a pre-digest save can lack the card names explaining a hand limit. The legacy reader still checks the actual limit, cards and pending choices. Rewinding across the transition checks the old position again. Computing a replacement digest today would only confirm what the current engine reconstructed.

### An update while someone is choosing

1. Replay accepted inputs and verify the resulting state. An illegal move, changed timing route or divergent digest stops recovery at that revision. Keep the recording intact and leave any rewind subject to the usual disclosure and consent rules.
2. If the pending buttons only moved, map them back into the published order. A click from the original tab still means the same thing.
3. If a verified older board now offers different choices, wording or prices, present the new question with fresh keys. Reject stale clicks, including bundled selections. This takes back zero moves and adds no artificial step. The original recording keeps the old offer. The writer stamp belongs to each board because an off-turn setting or a rewind can update the match version without replacing the board.

Play continues under the installed rules. Replaying the same choices cannot prove that changed code will compute the same future effect. A silent change to a value held only in a generator can escape verification until its consequence appears. Preserving every old behavior would require retaining and running historical rules. The current design keeps one rules engine and tests changes across the prompts they affect. Finished playback always uses the original authorized views.

### Migrating pre-digest saves

Run the [one-time migration](server/migrateSaves.ts) before deploying a reader that requires digests, and after importing a database that predates them. The migration works with the existing PostgreSQL schema. Use the release image with the runtime role's `DATABASE_URL`, its own build ID and a release number at least as new as the saved games. Use an image that contains the tool and still reads both formats for the first rollout. A push to main can deploy automatically, so stage that release separately. Keep all live and rollback writers on builds that understand schema 4.

1. Check a private backup by restoring it to a separate database. Rehearse the commands there, then run the dry run against the target. Use a dedicated connection to the game schema, outside a connection pool that swaps sessions.
2. Review any blocked saves before applying. The tool excludes expired games, discarded branches and games that can only be watched, including completed or abandoned Heist raids. It includes finished games that can still be rewound. A dry run makes no changes.
3. Apply once. Rerun if a match was busy or the job was interrupted. The final dry run must show zero `eligible`, `blocked` and `busy`. Run the ordinary save check before switching readers.

```sh
bun --no-env-file --no-install server/migrateSaves.ts --dry-run
bun --no-env-file --no-install server/migrateSaves.ts --apply
bun --no-env-file --no-install server/migrateSaves.ts --dry-run
bun --no-env-file --no-install server/checkSaves.ts
```

The default is a dry run. `eligible` counts verified games needing conversion and `positions` counts affected steps. `migrated` counts committed games. Exit 1 reports a blocked or busy match. Exit 2 indicates a command or database failure. Already committed games survive either exit. A blocked save's diagnostic is the first 16 hexadecimal digits of SHA-256 of the match ID. To locate it privately use `left(encode(sha256(convert_to(id,'UTF8')),'hex'),16)` on the matches table. Investigate with the original release and a private backup before retrying. Keep the old reader serving until all playable saves pass. For a rollback, the transitional reader can read converted games. To undo data changes, restore the backup separately and reconcile any later moves before cutover.

For local play, stop the standalone game before applying. Use `./with-bun npm run migrate:saves -- --dry-run` and `./with-bun npm run migrate:saves -- --apply` from the game directory. Replicas can keep serving during the online migration. The job reads one consistent branch, ends its snapshot before simulation, then locks the match without waiting and checks its row version. It checks the written bytes and commits each match separately. Compaction and a second migration cannot write concurrently.

The converter follows the head's parent links, checking both private hands, deck order, cards, counters, resources, run state and decisions. It maps positional buttons by their saved attributes and disambiguates repeated options by caption. If Smart would skip a recorded pause, it tries stopping at that window or before automatic trigger ordering and requires a unique match. It verifies existing digests before writing the current format and rejects contradictory evidence. Only the oldest chapter-one deal needs its three previously implicit opening cards written to the match setup. The tool replays the proposed semantic inputs again through normal recovery before writing anything.

The new digest records what this build reconstructed. A pre-digest view cannot independently prove a hidden value it never displayed. The private envelope records the migration build separately from the original view's build. Exported perspectives, original choices and captions, sharing, results, AI memory and deadlines are preserved.

### Migrating an existing recording

For a full archive, including retained side branches and playback-only games, use the same converter through [the archive command](server/migrateRecovery.ts). Use the release image that will serve the migrated games. Its `GAME_RELEASE_NUMBER`, `GAME_COMMIT_SHA` and `DATABASE_URL` identify the recovery build and database. Run `bun --no-env-file --no-install server/migrateRecovery.ts --dry-run` to reconstruct older recordings. Check a recovery backup before running the same command with `--apply`. Repeat the dry run to count any remaining conversions.

The migration follows each retained branch from its original deal. It checks each recorded board or private digest, carries forward the original seat views and private menus, and opens the converted branch through the ordinary save reader. Each converted input carries its parent's schema 4 digest. Some older inputs also identify a historical choice sequence that the serving engine needs to reproduce. Use a release that understands these inputs when restoring or rolling back a migrated database. An unstamped original offer remains identifiable so the server can refresh its buttons upon resuming play.

Each game commits separately under the match row lock. If a game changes during verification, rerun the command to use its latest state. Use `--verify` to reconstruct every retained branch again from the stored rows, including finished games. It exits unsuccessfully if a branch fails verification or an upgrade remains. The operation preserves move numbers, AI checkpoints, rewind boundaries and expiry dates.

### Checking an update

From the game directory, run `./with-bun npm run check:saves` against the checkout database, or supply `DATABASE_URL` for a restored copy. The [preflight](server/checkSaves.ts) reads small batches in read-only transactions, verifies every active ancestor and reports counts of unchanged, refreshed and blocked games. Use the candidate's release number for a numbered deployment. Exit 1 means at least one game is blocked. Exit 2 means the check could not run. This is an explicit check, separate from server startup.

To compare outcomes through subsequent decisions, set `REFERENCE_GAME` to a trusted prior game directory and run `./with-bun node --experimental-strip-types fuzz.ts 200 1`. This [sampler](fuzz.ts) compares both engines' private digests when available, moves, menus and views. It also replays every twentieth game with reversed menus and checks every decision. Review intentional differences and exercise both sides of a changed rule in a focused test.

### Adding rule state

- Keep lasting mutable data on the match or a component it owns. The [digest](engine/recovery.ts) includes enumerable data by default, including TypeScript-private fields. Keep optional inactive state undefined when it has no effect.
- A short-lived selection can stay local to its effect. Give each answer a stable [semantic identity](engine/choices.ts). The engine captures it once for every card, including through nested prompts. The existing sealed-bid field remains for schema 3 recordings.
- Keep presentation in projections. TypeScript checks new structured decision fields. Card definitions use stable IDs. Key order is canonical, deck and payment order matter, and past installations stay distinct from live ones.
- The [frozen positions](tests/engine/recovery.test.ts) protect both digest formats. Investigate a failure before changing expected bytes. Retain a verifier for older records when changing the representation. See the [card audit](CARD_AUDIT.md#choices-held-across-prompts) and [database regressions](tests/server/concurrentMatches.test.ts).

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

- `formatVersion: 1` identifies the snapshot and caption layout independently of the game rules. Gzip and plain JSON use the same version.
- `version` identifies the recovery schema and build at the match head. A different build does not prevent playback.
- [The file reader](ui/table/importReplay.ts) accepts older exports without `formatVersion` when they match the original layout. It checks the uncompressed size and board structure before playback. Unsupported format versions, missing catalog cards and invalid board positions are rejected. Re-exporting an imported file produces validated JSON and omits unknown fields. For a future breaking change, increment the format version, add a reader that maps previous versions to the new display model, and keep a round-trip test for the previous layout.

## Compression

Each database position is an independent DEFLATE stream. The writer uses level 6 and the reader also accepts older level-1 positions. The decision and recovery fields remain queryable.

To compact an existing database, use the release image with its runtime `DATABASE_URL`. Run `bun --no-env-file --no-install server/compactRecordings.ts --dry-run` to measure eligible recordings. After verifying a recovery backup, run the same command with `--apply`, then repeat the dry run to check for remaining work. Use a release whose live and rollback versions both understand `decisions.memory_rev`.

The tool preserves the exact decoded bytes of every position on the current replay path. It stores repeated AI checkpoints once, keeps revision links and captions on discarded branches, and clears the discarded payloads as an ordinary rewind would. Each match commits separately, so an interrupted pass can be rerun. PostgreSQL can reuse freed space after vacuum. The database and volume size counters may stay above the size of the live records.

Browsers with native gzip decoding request `compression: 'gzip'`. After checking access, filtering the whole active path and closing the read transaction, the server compresses that perspective in one gzip stream at level 3. The JSON reply value is `{encoding: 'gzip', data: <base64>}`. A single stream can reuse repeated board data across positions. WebSocket compression remains off. Requests without gzip support, older servers and replies that would grow use the original JSON value.

The server checks the 32 MiB limit before compression. [The browser](ui/table/replayFile.ts) also limits the expanded stream and keeps the gzip bytes with the selected perspective. **Moves → Export replay** can save those bytes as `.json.gz` or write the decoded `.json`. Plain replies offer JSON only. Gzip provides no encryption. Both downloads contain the same private information.

## Decision

Keep snapshots, visible events and private recovery inputs during the retention window. Use the installed card catalog for text, art and rulings. Do not archive old catalogs or images, or package them with replays. Both compression levels support independent playback of each retained position.

If an operation paid out five credits in the recording and now pays four, the replay still shows the five-credit gain and recorded balance. Inspecting the card shows today's wording. That mismatch is acceptable. Never simulate a past move to reconcile the two.

Keep canonical card IDs stable across renames, errata and format rotation. Removing an ID entirely is a separate compatibility risk. Some [change summaries](ui/table/changeSummary.ts) and [animations](ui/table/installMotion.ts) assume a lookup succeeds. Before removing IDs, support a generic unavailable-card display and skip effects that require the missing metadata. Preserve recorded captions, outcomes and privacy. A hidden card must still appear hidden.

The match-level version combines recovery schema 4 and a build ID. It can change after a compatible move or rewind. Earlier snapshots remain intact. When changing required fields in the recorded views, adapt old records on read and test playback against a prior recording.

Identity feedback is optional. Source IDs on resource receipts and install events identify a public ability. A silent `recover` event names the source and destination seat without including a card name or a hand handle. The player's `identityAbility` descriptor supplies costs and once-per-turn status for the owner’s live controls. Older recordings lacking these fields still play with their existing receipts. The viewer does not infer a missing source from the prose, and recovery checks continue to compare balances, cards and legal moves.

## When to revisit storage

The complete requested perspective must fit within 32 MiB of uncompressed RPC data. If long matches hit this limit, serve independently readable pages of full positions with a bound on decoded bytes. Compression alone won't change the limit.

If paging is introduced, follow the active parent path and filter for the authorized seat before compression. Bind each page to the match, head, branch and perspective. Recheck completion and permission on every request. Discard cached pages on a seat change or rewind. Keep the previous position in memory for animation across page boundaries.

### Size measurements

Hard AI played both seats under build `01510e0`, with no spectator or rewind. Larger matches may differ substantially. Sizes are decimal kB rounded to the nearest kB. Each block is a JSON array of up to 32 positions. Server measurements include all recorded perspectives and the menu. Runner measurements contain only the filtered view. Neither includes decisions, database overhead, the archive envelope or assets.

| Seed and decks | Positions | Server, previous DEFLATE 1 per position | Server, DEFLATE 6 blocks | Runner, raw | Runner, DEFLATE 6 blocks | Runner, patches in DEFLATE 6 blocks |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `replay-size-1`, built / docklands | 233 | 789 | 172 | 1,098 | 57 | 41 |
| `replay-size-22`, adv-nbn / adv-shaper | 791 | 3,002 | 648 | 4,028 | 195 | 122 |

The patch experiment starts each block with a full position, replaces changed arrays and updates or removes individual object fields. It saves another 16 and 73 kB respectively on the Runner pages. Zstandard level 3 on full Runner blocks used 44 and 125 kB. These are payload measurements only. Check CPU, peak decoded memory and seek latency on long games and phones before choosing a codec.

Keep the current independent database writes during play. If paging becomes necessary, build compressed pages on demand or cache completed timelines. A read cache alone won't shrink PostgreSQL. Compact stored history only if storage becomes a measured problem, preserving undo, parent links, random access and recovery data. Revisit deltas if full pages exceed budgets. Constrain them to one perspective, page and schema, with a full starting board, explicit deletions and checks of the base and resulting state. No patch should need another page to decode.
