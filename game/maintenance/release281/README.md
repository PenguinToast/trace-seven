# Normalize TypeScript saves while release 281 serves games

This is a one-time maintenance tool for release 281 (`d0f8d3714`). It
doesn't run in the game server. Keep the TypeScript writer online. Run
the [Rust transfer](../../rust/README.md#existing-live-games) separately
after stopping all game writers.

## Changes

* Pin an unversioned match to card pool 1, the original fallback. Restore
  every reachable rewind position with and without the pin. Preserve the
  absence of both wire and catalog fields inside pre-wire images so that
  their original card handles remain interpretable.
* For a head without timing fields or legacy timing flags, make its
  existing value of 0 explicit. For timing version 10, use version 11
  only where the release's ordinary live restore refreshes the offer.
  Preserve all other timings until the engine reaches a supported upgrade
  boundary. Never force a new offer through a partial payment.
* Compare the recorded state, both boards, the live offer, menu keys,
  decision state and private timing behavior with a shared offline key.
  Preserve unknown fields and every ancestor. Increment `recordingEpoch`
  on a frame change, so cached chains are invalidated.
* Leave finished, expired, pruned and concurrently changing games alone.
  Protect submitted reports, retained forks, pending controls and any
  future AI checkpoints. A rewind can leave empty descendant records
  containing labels. These have no frame dependency.

## Procedure

Use a private directory outside the checkout, with restricted permissions
and a database backup. Use the release's engine and its matching runtime
for byte generation. No production signing key is needed. For a local
synthetic check, run from `game/` with the release sources available.

```sh
node --experimental-strip-types --test maintenance/release281/verifyPosition.test.ts
```

1. Read a consistent snapshot of the eligible match headers and steps.
   Keep the original `matches.data` text, including deck insertion order.
   Collect `rev`, `parent`, `side` and binary `frame` from every nonempty
   step. Follow links from the head to the opening and reverse the list.
   Skip any game whose nonempty rows don't match this complete path.
2. Call [proposal](verifyPosition.ts) with the original header text and
   that list. An undefined result means skip. Exclude verification errors
   from the batch and investigate them individually. The returned row
   contains private save bytes. Never log it or put it under source control.
3. Replace the entire `-- VERIFIED_ROWS` line in a private copy of
   [normalize.sql](normalize.sql) with the returned rows, one per line.
   Review the generated SQL. Rehearse against a local copy and verify
   hashes, branch identity and epochs. A second application of the same
   payload must update nothing.
4. With explicit approval for the target database, apply a small batch
   through the documented write helper. Use psql autocommit. Each game
   takes its own short lock and skips busy or stale rows. The template
   assumes the release 281 schema in `public`. Never use the native
   importer for an online update.
5. Inspect the outcome counts even on success. Reconcile each candidate
   against the expected header and frame digest, or its original digest
   for a retained frame. Distinguish a later player move from a mismatch.
   Verify server health and test cold restore before continuing. A committed
   batch can be resumed with fresh proposals. Never overwrite a later move
   with an earlier snapshot. Discard private inputs and SQL after verification.
