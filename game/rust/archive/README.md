# Historical match archives

The Rust server uses [MatchHistory](src/history.rs) to read a recorded branch
for [playback](../server/src/native/matches/legacy.rs) and
[offline comparison](../server/src/native/matches/replay_audit.rs). Start each branch with
revision 0 and parent −1. Pass each row’s revision, parent and stored frame
to `push` in parent order. Rewinds can leave gaps. A rejected row leaves the
last verified head intact.

Schema 29 serves authenticated v5 recordings. A frozen export can mix T7 v3 compressed JSON, v4 [CBOR](src/packed.rs) and
v5 [Postcard](src/native.rs). All three use the same logical format.
The [reader](src/reader.rs) applies the recorded delta and checks the
SHA-256 digest of every reconstructed position, including preference
changes and fields unknown to this build. Canonicalization preserves
JavaScript key ordering and number formatting. The dictionary in
[packedKeys.json](packedKeys.json) has fixed wire indices.

For an offline rewrite, pass each nonempty frame to
[`native_frame`](src/native/encode.rs). It writes compressed v5 and compares
the decoded envelope to the source, including the original digest. A header
extension that v5 cannot express stops the rewrite. Preserve empty tombstones
and pass the complete match in strictly increasing revision order to
[`verify_forest`](src/history.rs) before committing. This checks every retained
position against its actual parent and revision, including reported forks.
An empty forest is valid for expired recordings. The caller must separately
check the expected head, row counts, ownership and retention metadata.

Rows can contain up to 1 MiB of decoded input. Each state has an 8 MiB
weight limit and each history has an 8 MiB canonical byte cache budget.
Retained revisions share unchanged subtrees. Total history memory also
depends on branch length and the amount of changed data.

## Access and recovery

The caller must check match permissions before selecting a perspective.
`Position::project` validates the recorded audience and redacts private
fields. `visible_move` hides other seats’ choices. Full replay requires a
separate grant and an explicitly recorded omniscient view. Keep
`trusted_omni` and the recovered engine image private.

A playable position additionally requires a valid engine image.
[Runtime](src/runtime.rs) resolves physical cards, links, timing and
pending effects. The [live checkpoint reader](../live/src/checkpoint.rs)
checks the reconstructed position before resuming play.

[Interrupted decisions](src/resolution/owners.rs) keep each activation
linked to its caller in the authenticated image. Recovery checks the source
copy and the outstanding break commitment before accepting a decision.
The [negative tests](src/resolution/owners/tests.rs) mutate every suspended
instruction in the frozen corpus. For intermediate decisions where the
corpus stores only the input path, an [offline reference script](tests/recovery/owner_forks.mjs)
records the owner links and local copy references. The Rust tests check
each path against the original inputs and run without a JavaScript runtime.

From `game/rust`, run `cargo test --locked -p trace7-archive` for malformed
frames, seat isolation and the frozen recovery fixtures.

## Checking a TypeScript replay snapshot

Run this offline on an authorized, private export. The readers do not connect
to a server or apply game actions. The TypeScript reader verifies the recorded
checksums and validates the projected boards. The Rust reader independently
rebuilds every position, checks the same checksums and compares a digest of
the complete selected facts in Corp, Runner, full and spectator order. Each
selected board is preceded by its audience bit. This compares event order,
causes, credit sources and hidden alternatives before either renderer
reformats captions or replaces historical handles. Rust then checks the
actor's playback move and runs each board through the wire privacy filter.
It compares every field after filtering, allowing only full-view orientation
and the Runner's masked HQ handles and order. Even then the multiset of
disclosed HQ cards must agree. This catches losses during filtering such as
dropping a compact replacement event's link to its exact card copy.

Prepare a file per match named by a numeric ordinal with the extension
`.play`. Keep expired entries in the manifest. The first line is a JSON
object with `head`, the optional `winner` and the optional `replayExpired`.
Subsequent lines hold revision, parent, actor and base64 frame separated by
tabs. Use all nonempty frames in increasing revision order including
retained forks. Keep the match header and frames in the same read snapshot.
An expired entry with no frames must have `head: -1` and `replayExpired: true`.

With `ARCHIVE_SNAPSHOT` pointing to the export directory and `MANIFEST`
to an independently counted list of ordinals, one per line, run from
`game/rust` in a shell with pipe failure propagation enabled.

```sh
set -o pipefail
export ARCHIVE_SNAPSHOT
node --experimental-strip-types archive/verifyFacts.mjs "$ARCHIVE_SNAPSHOT" < "$MANIFEST" |
  cargo test --release --locked --offline -p trace7-archive --lib \
    project::parity::retained_branches -- --exact --ignored --nocapture
```

The crate-local test keeps the unredacted projection inaccessible to server
code. To also check expansion of compact links and captions, use the same
inputs in the following test. For a smaller control, point `MANIFEST` at a
subset of ordinals. Each entry still checks all retained revisions.

```sh
node --experimental-strip-types archive/verifyFacts.mjs "$ARCHIVE_SNAPSHOT" --expanded < "$MANIFEST" |
  cargo test --release --locked --offline -p trace7-server --features replay-audit \
    expanded_archive_disclosures -- --ignored --nocapture
```

This compares the browser's `restoreView` with the server's `messages::expand`.
Only sanitized boards reach the server reader. The comparison covers logs,
event and payment sources, receipts, cascades, runs and outcome details. It
includes English spelling variants and the distinction between an explicit
copy and one borrowed from a visible cause.

For each pipeline check both exit statuses, total entries including expired
ones, and total retained frames against the selected inventory. Keep even
the intermediate hashes private. The browser's localized rendering and
resolution under current rules are separate checks.

### Rollout verification

The [case review](../REPLAY-AUDIT.md) used an export of 10,863 matches.
Both readers agreed on all 1,159,102 retained revisions in 10,533
recordings, including five revisions outside the current branches.
The check covered 3,493,349
audience views, including 16,043 spectator views. The other 330 entries
had expired with no frames. They contributed to the inventory count only.

The separate caption and link expansion check covered the same 3,493,349
views and found no differences between the browser and server readers.
Each of 85 disjoint batches had matching totals and zero errors in both
checks. This verifies historical playback even for games that cannot
reach the same outcome under current rules. It does not recover missing
commands or authorize a live conversion.

Earlier checks covered 10,512 recordings and 3,483,173 views after
backfill, then 10,518 recordings and 3,485,585 views on the export that
identified the 25 differences. Counts can change as games finish and
checkpoints expire.
Repeat both checks for a later export. See the [rules replay
check](../README.md#auditing-retained-games) for the limits on
reconstructing old inputs after compaction.
