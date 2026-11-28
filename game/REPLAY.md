# Watching a recorded match after a game update

## What ships today

A completed match is watchable without simulating the game. A playable save has a stricter requirement. The engine must be able to reconstruct the decision it was waiting on, including private information and automatic timing choices.

| Layer | Contents | Used for |
| --- | --- | --- |
| PostgreSQL `matches.data` | Seats, decks, seed, scenario, current head and branch, result, rules fingerprint and sharing votes | Finding a match, authorizing access and setting up recovery |
| `steps.frame` | Independently DEFLATE-compressed JSON containing the full Corp, Runner, available omniscient and optional spectator views, reversibility and a private pending menu | Display and verification at the opening and after each accepted input |
| `steps.key`, `decisions` | Wire key, semantic input, selected targets and timing route where applicable, plus the turn, phase, caption and AI checkpoint | Rebuilding the suspended engine, undo and descriptions |
| Replay RPC and download | Gzipped or plain JSON containing `{version, perspective, branch, views, decisions, cardBacks}`. Index 0 is the opening position. Each later caption describes the transition to the view at the same index. | Read-only playback from one authorized perspective |

The optional `cardBacks` object contains the public design names for `corp` and `runner` from the match seats. Every perspective uses the same pair. The server stores no images or per-card cosmetic data. A missing or unknown design displays as Classic.

[The writer](server/matchStore.ts) stores outcomes at decision boundaries. Automatic effects can resolve together within a step. [Views](types.ts) include card locations, counters, subroutines, resources, run state, prompts, actions and visible events. [The transcript](engine/transcript.ts) keeps a rolling log plus the whole latest decision on current recordings. The player animates adjacent frames using recorded events and differences. Exact original timing, hover gestures and every intermediate board inside an automatic sequence aren't recorded.

[The reader](server/history.ts) follows parent revisions back from the head. An accepted rewind leaves abandoned steps in storage but excludes them from playback. Replay indexes are contiguous. Database revisions can have gaps. In multiplayer, each seat gets its own view until both agree to share. The server masks private choices and central access handles. A downloaded perspective includes its visible actions, but excludes the seed, private menu identities, AI memory and semantic recovery inputs. Downloaded JSON currently has no in-game file reader.

[Recovery](server/recording.ts) reconstructs the coroutine from the deal and recorded choices or a verified live checkpoint. A changed [rules fingerprint](version.ts) requires checking every board along the active path and the pending menu. Divergence blocks continuation. The displayed board is insufficient to reconstruct queued effects, private variables and random state. Matching projected states also cannot prove all future rules behavior is identical.

## Compression

Each database position uses DEFLATE level 1 so that a single step can be read independently. The separate decision and recovery fields remain queryable. No stored games need to be rewritten.

Browsers with native gzip decoding request `compression: 'gzip'`. After checking access, filtering the whole active path and closing the read transaction, the server compresses that perspective in one gzip stream at level 3. The JSON reply value is `{encoding: 'gzip', data: <base64>}`. A single stream can reuse repeated board data across positions. WebSocket compression remains off. Requests without gzip support, older servers and replies that would grow use the original JSON value.

The server checks the 32 MiB limit before compression. [The browser](ui/table/replayFile.ts) also limits the expanded stream and keeps the gzip bytes with the selected perspective. **Moves → Export replay** can save those bytes as `.json.gz` or write the decoded `.json`. Plain replies offer JSON only. Gzip provides no encryption. Both downloads contain the same private information.

## Decision

Keep the current snapshots, visible events and private recovery inputs. Use the installed card catalog for text, art and rulings. Do not archive old catalogs or images, or package them with replays. No database migration or delta format is needed.

If an operation paid out five credits in the recording and now pays four, the replay still shows the five-credit gain and recorded balance. Inspecting the card shows today's wording. That mismatch is acceptable. Never simulate a past move to reconcile the two.

Keep canonical card IDs stable across renames, errata and format rotation. Removing an ID entirely is a separate compatibility risk. Some [change summaries](ui/table/changeSummary.ts) and [animations](ui/table/installMotion.ts) assume a lookup succeeds. Before removing IDs, support a generic unavailable-card display and skip effects that require the missing metadata. Preserve recorded captions, outcomes and privacy. A hidden card must still appear hidden.

The match-level version combines recovery schema 2 and a rules fingerprint. It can change after a compatible move or rewind. Earlier snapshots remain intact. When changing required fields in the recorded views, adapt old records on read and test playback against a prior recording.

## When to revisit storage

The complete requested perspective must fit within 32 MiB of uncompressed RPC data. If long matches hit this limit, serve independently readable pages of full positions with a bound on decoded bytes. Compression alone won't change the limit. A separate versioned file reader would be useful if players need to open exported JSON. Neither change is required for watching ordinary saved matches after a rules update.

If paging is introduced, follow the active parent path and filter for the authorized seat before compression. Bind each page to the match, head, branch and perspective. Recheck completion and permission on every request. Discard cached pages on a seat change or rewind. Keep the previous position in memory for animation across page boundaries.

### Size measurements

Hard AI played both seats under build `01510e0`, with no spectator or rewind. Larger matches may differ substantially. Sizes are decimal kB rounded to the nearest kB. Each block is a JSON array of up to 32 positions. Server measurements include all recorded perspectives and the menu. Runner measurements contain only the filtered view. Neither includes decisions, database overhead, the archive envelope or assets.

| Seed and decks | Positions | Server, current DEFLATE 1 per position | Server, DEFLATE 6 blocks | Runner, raw | Runner, DEFLATE 6 blocks | Runner, patches in DEFLATE 6 blocks |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `replay-size-1`, built / docklands | 233 | 789 | 172 | 1,098 | 57 | 41 |
| `replay-size-22`, adv-nbn / adv-shaper | 791 | 3,002 | 648 | 4,028 | 195 | 122 |

The patch experiment starts each block with a full position, replaces changed arrays and updates or removes individual object fields. It saves another 16 and 73 kB respectively on the Runner pages. Zstandard level 3 on full Runner blocks used 44 and 125 kB. These are payload measurements only. Check CPU, peak decoded memory and seek latency on long games and phones before choosing a codec.

Keep the current independent database writes during play. If paging becomes necessary, build compressed pages on demand or cache completed timelines. A read cache alone won't shrink PostgreSQL. Compact stored history only if storage becomes a measured problem, preserving undo, parent links, random access and recovery data. Revisit deltas if full pages exceed budgets. Constrain them to one perspective, page and schema, with a full starting board, explicit deletions and checks of the base and resulting state. No patch should need another page to decode.
