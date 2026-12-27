# Historical match archives

The Rust server uses [MatchHistory](src/history.rs) to read a recorded branch
for [playback](../server/src/native/matches/legacy.rs). Start each branch
with revision 0 and parent −1. Pass each row’s revision, parent and stored frame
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
corpus stores only the input path, the [frozen answers](tests/recovery/owner_forks.json)
preserve owner links and local copy references. The [recovery tests](tests/recovery.rs)
pin the original bytes and check each path without a JavaScript runtime.

From `game/rust`, run `cargo test --locked -p trace7-archive` for malformed
frames, seat isolation and the frozen recovery fixtures.

## Rollout verification

[The original comparison](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/rust/archive/README.md#checking-a-typescript-replay-snapshot)
required the retired pre-conversion tables. For a current restore, follow
[the native verification procedure](../../deploy/README.md#native-database-recovery).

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
