# Legacy match archives

The Rust server uses [MatchHistory](src/history.rs) to read a recorded branch
for [playback](../server/src/native/matches/legacy.rs) or
[import](../server/src/native/matches/import.rs). Start each branch with
revision 0 and parent −1. Pass each row’s revision, parent and stored frame
to `push` in parent order. Rewinds can leave gaps. A rejected row leaves the
last verified head intact.

A branch can mix T7 v3 compressed JSON, v4 [CBOR](src/packed.rs) and
v5 [Postcard](src/native.rs). All three use the same logical format.
The [reader](src/reader.rs) applies the recorded delta and checks the
SHA-256 digest of every reconstructed position, including preference
changes and fields unknown to this build. Canonicalization preserves
JavaScript key ordering and number formatting. The dictionary in
[packedKeys.json](packedKeys.json) has fixed wire indices.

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
