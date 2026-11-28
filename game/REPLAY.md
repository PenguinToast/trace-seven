# Watching a recorded match after a game update

## What ships today

A completed match is watchable without simulating the game. A playable save has a stricter requirement. The engine must be able to reconstruct the decision it was waiting on, including private information and automatic timing choices.

| Layer | Contents | Used for |
| --- | --- | --- |
| PostgreSQL `matches.data` | Seats, decks, seed, scenario, current head and branch, result, rules fingerprint and sharing votes | Finding a match, authorizing access and setting up recovery |
| `steps.frame` | Independently DEFLATE-compressed JSON containing the full Corp, Runner, available omniscient and optional spectator views, reversibility and a private pending menu | Display and verification at the opening and after each accepted input |
| `steps.key`, `decisions` | Wire key, semantic input, selected targets and timing route where applicable, plus the turn, phase, caption and AI checkpoint | Rebuilding the suspended engine, undo and descriptions |
| Replay RPC and JSON download | `{version, perspective, branch, views, decisions}`. Index 0 is the opening position. Each later caption describes the transition to the view at the same index. | Read-only playback from one authorized perspective |

[The writer](server/matchStore.ts) stores outcomes at decision boundaries. Automatic effects can resolve together within a step. [Views](types.ts) include card locations, counters, subroutines, resources, run state, prompts, actions and visible events. [The transcript](engine/transcript.ts) keeps a rolling log plus the whole latest decision on current recordings. The player animates adjacent frames using recorded events and differences. Exact original timing, hover gestures and every intermediate board inside an automatic sequence aren't recorded.

[The reader](server/history.ts) follows parent revisions back from the head. An accepted rewind leaves abandoned steps in storage but excludes them from playback. Replay indexes are contiguous. Database revisions can have gaps. In multiplayer, each seat gets its own view until both agree to share. The server masks private choices and central access handles. A downloaded perspective includes its visible actions, but excludes the seed, private menu identities, AI memory and semantic recovery inputs. Downloaded JSON currently has no in-game file reader.

[Recovery](server/recording.ts) reconstructs the coroutine from the deal and recorded choices or a verified live checkpoint. A changed [rules fingerprint](version.ts) requires checking every board along the active path and the pending menu. Divergence blocks continuation. The displayed board is insufficient to reconstruct queued effects, private variables and random state. Matching projected states also cannot prove all future rules behavior is identical.

## Remaining risks

- Card titles, types, printed stats, text, art, rulings and some result labels come from the installed game. A missing ID can break the viewer. An erratum can silently make an old play look wrong.
- `version` combines recovery schema 2 and a rules fingerprint. The match adopts a new fingerprint after a compatible move or rewind. Earlier positions lack their own version stamps.
- The download mirrors the live UI's `View` type. Changes such as renaming a required field can break older files. Actor and choice are combined in a display string.
- The entire requested timeline must fit within 32 MiB of uncompressed RPC data. A large match can be intact in PostgreSQL and still be unavailable in Replay.

## Proposed archive format

Keep independent full snapshots as the authority for board state. Record ordered effects for explanations and animation. Keep recovery private. Give the read-only archive its own schema number and reader. It should work with the engine, AI and current card catalog unavailable.

For example, suppose a future update changes an operation's payout. The archived credit total is the balance to display. A recorded gain explains it and the historical card face shows the original wording. If the animation is unsupported, display the balance and caption. Never add the gain to the stored total or apply the new card program.

### Records and boundaries

| Record | Required contents |
| --- | --- |
| Manifest | Archive schema, perspective, opening and final indexes, result and reason, page ranges and hashes, turn and score index, versions used on this branch |
| Version entry | First index, frame schema, rules fingerprint, public card catalog hash. The entry covers positions until the next version entry. |
| Position | Index, structured actor and seat-visible caption, complete resulting board, new log entries and typed effects for this transition |
| Public catalog | Card IDs and faces, title, text with symbols, printed stats, faction, subtypes, printing and art references by content hash |

1. Stamp each new stored step with its frame schema, rules fingerprint and catalog hash, outside the board compared during recovery. Capture the acting seat's caption at write time. Keep the private input schema independent. Write the opening and each decision atomically with its metadata. A rewind moves the head without restamping its ancestors.
2. Define a read-only board schema with explicit fields for players, ordered zones, visible card handles and faces, hosted cards, counters, current strength, subroutines, runs, prompts, mission progress and result. Keep pending choice descriptions where useful. Exclude executable keys, UI hints and layout. Model hidden, absent and unknown separately. A missing face must never inherit the previously revealed one.
3. Keep visible events in order, including silent events and multiple changes that cancel out. New records should identify each event by position and seat-local ordinal and give its visible source, target, amount and destination where applicable. Preserve prose if a client skips an unfamiliar cue. When converting old views, use log counts and event offsets to remove rolling duplicates. Preserve the available order within each stream without inventing chronology across streams.
4. Save the complete public catalog once per content hash, with immutable art objects where available. The current source catalog is about 91 kB gzipped. Its contents are identical for every player, so it reveals nothing about which unseen cards are in a deck. Store no secret or unreleased scenario material in that public dictionary. Keep archived art independently of short-lived release bundles. Ship the catalog text in exports. If art is missing or its digest differs, render a legible card from the historical text and stats. Never silently substitute a newer printed face.
5. Bind the board, card zoom, log references, move list, inspectors and overlays to a read-only catalog for the relevant position. Capture mission and result wording where it depends on changing content. Use recorded historical rulings if available or clearly label current rulings. Never replace the global live catalog. On a version boundary, show the update and start a fresh motion timeline. Earlier log entries retain their original references.

### Privacy and loading

Follow the authorized parent path first, then filter each position for the requesting seat, then compress. Reapply current privacy protections using historical card metadata. Never infer hidden cards from later reveals. Keep the opening decklist only for a seat entitled to see it. Public spectating and permission to see a finished opponent replay are separate. Keep the seed, original private IDs, menus, timing route, other branches and raw commands server-side.

Serve an index and independently readable pages, initially up to 32 full positions with a second limit on decoded bytes. The client loads the selected page and prefetches the next. Carry the preceding position in memory for animation across a page boundary. Direct seeks need only the target page. Page the log separately for long histories. Enforce limits on page size, catalog size, outstanding requests and decompression. Explicitly handle an oversized single position. Compression alone doesn't solve the current response limit.

Bind each page to the match, head, branch, perspective and format. Recheck authorization and completion on every request, including cache hits. Reject stale requests after reopening. Scope all indexes, sizes and digests to the permitted content. Clear pending requests, prefetched pages, tooltips and animations when the viewer switches seats.

Exports should package the same manifest, pages and referenced catalogs for a local read-only reader. Validate schemas, counts, ranges, hashes and decoded size before use. Hashes detect corruption but do not certify authorship. Never execute archived code, follow arbitrary asset URLs or accept an export as a server save. If a page fails, mark the gap and let the user seek to the next intact page.

### Why start with full positions?

Hard AI played both seats under build `01510e0`, with no spectator or rewind. Larger matches may differ substantially. Sizes are decimal kB rounded to the nearest kB. Each block is a JSON array of up to 32 positions. Server measurements include all recorded perspectives and the menu. Runner measurements contain only the filtered view. Neither includes decisions, database overhead, the archive envelope or assets.

| Seed and decks | Positions | Server, current DEFLATE 1 per position | Server, DEFLATE 6 blocks | Runner, raw | Runner, DEFLATE 6 blocks | Runner, patches in DEFLATE 6 blocks |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `replay-size-1`, built / docklands | 233 | 789 | 172 | 1,098 | 57 | 41 |
| `replay-size-22`, adv-nbn / adv-shaper | 791 | 3,002 | 648 | 4,028 | 195 | 122 |

The patch experiment starts each block with a full position, replaces changed arrays and updates or removes individual object fields. It saves another 16 and 73 kB respectively on the Runner pages. Zstandard level 3 on full Runner blocks used 44 and 125 kB. These are payload measurements only. Check CPU, peak decoded memory and seek latency on long games and phones before choosing a codec.

Keep the current independent database writes during play. Build compressed pages on demand or cache completed timelines. A read cache alone won't shrink PostgreSQL. Compact stored history only if storage becomes a measured problem, preserving undo, parent links, random access and recovery data. Revisit deltas if full pages exceed budgets. Constrain them to one perspective, page and schema, with a full starting board, explicit deletions and checks of the base and resulting state. No patch should need another page to decode.

### Rollout and acceptance

1. Preserve new history first. Add an immutable catalog store through a new database migration. Publish and verify catalogs before writers reference them. Ship readers that understand both old and stamped frames before changing writers. Don't bump the recovery fingerprint just to change the download format.
2. Test a frozen recording against a changed payout, a renamed or removed card, a missing image, a double-sided identity, mixed versions and a rewind across an update. Compare the original positions, outcomes, text and seat visibility. Confirm the viewer works with no engine or live card dependency. A move with incompatible outcomes must still fail recovery without changing any saved row.
3. Add paged playback and file reading behind an explicit format version. Check seeking, autoplay across page boundaries, a match exceeding the old cap, an unsupported effect, a bad page and a seat change while a page is loading. Test that changing an unseen card or an abandoned branch leaves the authorized output unchanged.
4. Adapt legacy recordings on read and retain the originals. Recover historical content only with reliable provenance. An unstamped prefix can span several releases. Label missing historical text or events as unavailable and any current-card lookup as current. Never regenerate past moves or claim that today's catalog was the original. Unknown required schemas should produce an explicit compatibility message.
