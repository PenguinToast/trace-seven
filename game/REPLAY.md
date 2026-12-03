# Watching a recorded match after a game update

## What ships today

A completed match is watchable from its recording without simulating the game. A playable save has a stricter requirement. The engine must be able to reconstruct the decision it was waiting on, including private information and automatic timing choices.

New finished views carry an optional `winCondition` code alongside the recorded `reason` caption. Playback keeps the original wording. Progression and match controls use the code, and [the result reader](outcomes.ts) recognizes captions from older recordings. Resource receipts identify a single source card only when the viewer can already see its name. Older receipts without this ID remain separate from card destinations. The public event log retains its line format. [Log helpers](logEvents.ts) write and recognize its turn dividers.

| Layer | Contents | Used for |
| --- | --- | --- |
| PostgreSQL `matches.data` | Seats, decks, seed, scenario, current head and branch, result, rules fingerprint and sharing votes | Finding a match, authorizing access and setting up recovery |
| `steps.frame` | Independently DEFLATE-compressed JSON containing the full Corp, Runner, available omniscient and optional spectator views, reversibility and a private pending menu | Display and verification at the opening and after each accepted input |
| `steps.key`, `decisions` | Wire key, semantic input, selected targets and timing route where applicable, plus the turn, phase, caption and AI checkpoint | Rebuilding the suspended engine, undo and descriptions |
| Replay RPC and download | Gzipped or plain JSON containing `{formatVersion, version, perspective, branch, views, decisions, cardBacks}`. Index 0 is the opening position. Each later caption describes the transition to the view at the same index. | Read-only playback from one authorized perspective |

The optional `cardBacks` object contains the public design names for `corp` and `runner` from the match seats. Every perspective uses the same pair. The server stores no images or per-card cosmetic data. A missing or unknown design displays as Classic.

[The writer](server/matchStore.ts) stores outcomes at decision boundaries. Automatic effects can resolve together within a step. New positions use DEFLATE level 6 and older frames decode unchanged. If an AI checkpoint is identical to the parent’s, `decisions.memory_rev` points directly to the full checkpoint on the same branch. A restart and rewind never have to follow a chain of references. A multiplayer seat waiting for the other player can change timing and funding preferences without recording another board. The server keeps only the latest values for that seat, includes them privately in its live view, and applies them with the next input. An intervening rewind discards the pending changes. [Views](types.ts) include card locations, counters, subroutines, resources, run state, prompts, actions and visible events. [The transcript](engine/transcript.ts) keeps a rolling log plus the whole latest decision on current recordings. The player animates adjacent frames using recorded events and differences. Exact original timing, hover gestures and every intermediate board inside an automatic sequence aren't recorded.

[The reader](server/history.ts) follows parent revisions back from the head. Once the rewind target has been reconstructed successfully, the same transaction clears discarded board payloads, semantic inputs and AI checkpoints above it. Parent links and decision captions remain so a bug report opened before a rewind can still identify the move. An older discarded branch may retain its payload until a subsequent rewind or recording expiry. Replay indexes are contiguous. Database revisions can have gaps. In multiplayer, each seat gets its own view until both agree to share. The server masks private choices and central access handles. A downloaded perspective includes its visible actions, but excludes the seed, private menu identities, AI memory and semantic recovery inputs.

The live match stores the seat and earliest eligible parent for an instant rewind. Each decision either extends that seat’s window, starts a new one for the other seat or closes it when information is revealed. The server checks the selected parent against the active branch. Reversing an opponent’s response by agreement or seeing them undo it cannot reopen your earlier window. The multiplayer notice contains only the initiating side, number of decisions, restored turn and branch. Neither the window nor the notice is part of an exported replay.

[Recovery](server/recording.ts) reconstructs the coroutine from the deal and recorded choices or a verified live checkpoint. A changed [rules fingerprint](version.ts) requires checking every board along the active path and the pending menu. Divergence blocks continuation. The displayed board is insufficient to reconstruct queued effects, private variables and random state. Matching projected states also cannot prove all future rules behavior is identical.

## Proposed change to live recovery

Leave playback on the recorded views. The viewer can apply the player's current card art to a visible face without changing the recording. Resuming a match poses a different question. Can today's engine reproduce the decisions already made and safely accept the next input?

Two experiments with the starter decks and seed `compat-01` show why comparing filtered views is unreliable. Both used an opening recorded under a different fingerprint.

| Change to the older game | Result with schema 2 | Desired result |
| --- | --- | --- |
| Add a purely visual `animationCue` to the Corp view | Recovery rejects the save because the field is absent from the display exclusion list. | Resume normally. |
| Call `random(1, false)` once after the deal | The views and menus match. Recovery succeeds, then the same Corp mulligan produces a different hand. | Detect the changed random cursor before accepting another move. |

Keep replaying [semantic choices and timing decisions](engine/replay.ts) from the original deal. The suspended generator can hold work that a board snapshot cannot restore. For new steps, have the engine produce a versioned, server-private digest at each decision. Give it an explicit input type covering ordered zones and hidden cards, counters and flags, pending effects, run and scenario state, decision owner and timing, and the random and card ID cursors. Use stable IDs for references, preserve meaningful order and sort unordered collections. Keep rendering, logs, cosmetics and spectator settings out of this type. Keep the separate pending-menu check so a button already sent to a player still selects the same action.

Use a build identifier to decide when to recheck the whole branch. The current hand-maintained list includes presentation code and misses inputs such as the puzzle definitions used by `deal`. A conservative check on a new server build is acceptable if it compares small digests without inflating the recorded views. Keep the release ordering guard during rolling deployments. A successful check means the history agrees and play can continue under the current rules. It cannot guarantee that every future card will behave as it did in the earlier release.

Start by writing the digest alongside the existing private step input and comparing both methods on a small collection of saved matches. Include a mid-run response, a random access, a Heist reward, a pending payment and a rewind across a release. Keep the existing verifier for steps written before the new field, including older ancestors reached by rewind. Never manufacture evidence for those steps by replaying them on today's engine. On divergence, preserve the recording and report the first incompatible revision without exposing private data. No digest or seed belongs in a replay download.

## Retention

New guest solo games expire 30 days after the last move, including the initial deal or a rewind. Viewing does not extend the deadline. The server hides expired games immediately and the cleanup sweep deletes their summaries, decisions, all recording branches and linked receipts. Registration on the same site and browser claims unexpired matches in the account transaction. Their original finish times still determine replay expiry. Games predating the guest policy retain their previous deadlines.

For a registered player, a recording expires 90 days (90 × 24 hours) after the match ends. Unfinished games have no deadline. Rewinding to an unfinished position clears the deadline. Finishing again starts a fresh 90 days. Viewing, sharing and chatting never extend it. Old finished saves only had a start date. Their first cleanup pass sets a deadline 90 days ahead, allowing time to export them.

The server closes access to the recording at the deadline, including replay, log, final board, rewind and watch links. The [cleanup job](server/replayRetention.ts) runs at startup and daily. It rechecks the match under a row lock and deletes the steps and decisions on **all branches**, private decks, seed, chat and any room still attached to that match. A reused room is left alone. An unavailable or locked record can be retried on a later pass. Physical deletion may lag the deadline. Backups and downloaded files have their own lifetimes.

The match row keeps the seats, identities, start date, mode, winner, reason, turn, score, cosmetics and progression metadata, including lesson and puzzle completion and Adaptive difficulty. Expired results are still searchable in Match history. The history entry no longer opens a playable table. No change to the database schema or operator-managed cron job is required.

## Match limits and history

On public servers, each player has 2,000 recording slots, including up to 16 unfinished matches. Each multiplayer game counts once for each participant. Solo games, puzzles and lessons also use slots. An expired result takes no slot even if the cleanup job hasn't run. Reopening a finished match uses its existing slot and requires room under the unfinished-match limit. The separate [server storage limit](SECURITY.md) still applies.

Match history shows 30 results per page, newest start first, with the match ID breaking ties. Search and status counts apply across the entire history. Puzzles have their own library. Signing in loads recent games, open tables, rematch offers and the results needed for progression. Reopening a match refreshes progress, and a campaign briefing can look up an earlier story run separately.

The [archive reader](server/matchArchive.ts) checks the player's current row ownership and PostgreSQL row version on every request. It caches up to 8,192 seat-specific summaries per server process and fetches changed match rows in batches. The cache contains no private decks or frames. Search and sorting run on the server across that player's summaries, so cost can still grow with lifetime history. The browser receives only the requested page.

## Portable file format

Choose **Export replay** beside a finished game in Match history, or **Moves → Export replay** during playback. Select the view you want to keep. Each file contains one authorized perspective along the current branch. **Both** includes both hands and deck order. Anyone with a file can see everything it contains.

**Match history → Import replay** opens a file locally with the same board, sounds, controls and log. The recording stays in memory while open. It is never uploaded, added to account history or executed as engine inputs. Flip a Both recording to see the table from the opposite seat. A one-seat file cannot reveal the other seat’s private view. Files are editable and cannot prove a match result.

- `formatVersion: 1` identifies the snapshot and caption layout independently of the game rules. Gzip and plain JSON use the same version.
- `version` remains the rules fingerprint and recovery schema at the match head. A different fingerprint does not prevent playback.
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

The match-level version combines recovery schema 2 and a rules fingerprint. It can change after a compatible move or rewind. Earlier snapshots remain intact. When changing required fields in the recorded views, adapt old records on read and test playback against a prior recording.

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
