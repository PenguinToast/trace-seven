# Rust release and reference checks

Build from the repository root with the release media available.

```sh
docker buildx bake -f game/deploy/ci.hcl integration-ci native native-tests
```

The `native` Bake target builds the Dockerfile’s default `runtime` as
`netrunner-native:ci`. It starts `/usr/local/bin/trace7-server` as UID 1000,
binds to loopback and uses the read-only R2 redirect index. The HTTPS proxy
must share that network namespace. Node builds the browser and verifies its
opening script and style against the [reviewed pins](../rust/assets/browser.json).
The release contains neither a JavaScript runtime nor the offline media catalog.

The separate `netrunner-integration:ci` image contains the TypeScript reference
suite and the external Node client. The `native-tests` target runs Rust
server, database and archive tests including frozen recordings. A disposable
PostgreSQL cluster on a private socket checks archived links with both guest
policies, seat restrictions, expiry, key rotation and revocation after restart.
Run the
[release workflow](../../.github/workflows/production.yml) against disposable
PostgreSQL to exercise the built images. Building alone skips these database
and two-replica checks.

* The reference suite runs independently. Its initializer supplies the original
  migration history through 25. The [upgrade fixture](upgrade-fixture.mjs)
  verifies checksums and installs the published migrations through 28.
* CI checks that a shared writer lease blocks the upgrade and that unverified
  populated storage stays on 28. It checks both a clean install and an empty
  upgrade to 29, including runtime grants.
* Two Rust replicas reopen synthetic guest games in both directions. The
  [probe](check-native.mjs) checks a pending Corp hand and submits a move
  with a fresh signed offer. It also checks proxy admission, CSP hashes,
  media redirects and WebSocket login. Guest credentials stay in pipes.
  CI repeats initialization with both replicas serving, verifies archives
  and checks playable saves.

From `game/`, build `trace7-init` and `trace7-server` in the same profile
and run the [local hosted drill](../rust/checkHosted.mjs) as an unprivileged
user with PostgreSQL tools on `PATH` and database variables unset.

```sh
cargo build --locked --release --manifest-path rust/Cargo.toml -p trace7-database -p trace7-server
node --experimental-strip-types rust/checkHosted.mjs
```

For changes to saved hands or historical reports, also run the local
checks below. Leave both database URLs unset. These tests use temporary
schemas on the checkout's private PostgreSQL socket. The Rust report
tests exercise pinned forks and replay cursors across pruned tails.

```sh
./postgres run node rust/nativeTest.mjs
./postgres run node --experimental-strip-types rust/checkResume.mjs
./postgres run node --experimental-strip-types rust/checkTiming.mjs
./postgres run cargo test --locked --manifest-path rust/Cargo.toml -p trace7-server \
  --bin trace7-server native::admin::tests::directory::pinned:: -- --ignored
```

## Upgrade to schema 29

### Hosted rolling handoff

Keep the current writer serving. A database owner can prepare the archive
projection separately while the ledger remains at 28. First complete the
conversion, evidence and isolated restore checks below. Build and verify the
indexed replacement separately. Publish the view, restricted grants, owner
marker and [annotation triggers](../rust/database/sql/online_annotations.sql)
in one transaction. Use NOWAIT for the name swap and defer it on contention.
The published archive must reproduce every original summary, retained frame,
report pin and sealed payload. Keep the original tables until the rollout
finishes. Never take a write-blocking lock on native saves or account tables.

With the [handoff checks](../rust/database/sql/online_transition.sql) satisfied,
the initializer verifies the projection without applying the offline migration.
The old and new writers use the same owner locks. Both see guest claims and
Heist abandonment, while only the new reader handles archived replay links.
After the final old process exits, confirm the new release receipt, all
permissions, live saves and archive readbacks. Compare effective records and
the original evidence again, then remove only the transition objects and
superseded tables with restrictive drops. Record the exact 29 ledger entry
in the same transaction. Keep the game serving and complete an independent
encrypted backup and restore of 29.

### Offline initializer

[Migration 29](../rust/database/sql/retire_recordings.sql) is **offline**
with minimum runtime **29**. It retires `rooms`, `matches`, `steps`,
`decisions` and `puzzle_snapshots` using restrictive drops. A clean install
or an upgrade with empty original tables and no archives requires no proof.
A populated installation requires an independently verified conversion and
a restore drill. A normal rolling update cannot perform this transition.

1. While 28 serves, confirm a recoverable encrypted backup with the original
   signing key, accounts, access grants, reports, puzzle history, receipts,
   live saves and all source and archive rows. Verify the backup independently
   on an isolated restore. Keep the 28 binaries and recovery material private.
   Check storage, WAL headroom and the backup verifier's support for both
   schemas before proceeding.
2. Complete all pending conversions using the **schema 28** release and its
   operator procedure. Only that release can compare the original rows with
   their sealed replacements. Require zero eligible, blocked, missing or
   divergent records. Check every branch and tombstone, retained report pins,
   seat visibility, results and unexpired playable saves. Preserve historical
   playback without inventing playable positions. Stop on any mismatch.
3. Run [recording_evidence.sql](../rust/database/sql/recording_evidence.sql)
   read-only on the intended schema immediately before and after the final
   successful source comparison. The two 64-character digests must agree.
   The query covers the source rows, archived bytes and signing key. It cannot
   prove successful conversion or backup recovery on its own. Keep the result
   in the private operator session. Never print row data, credentials or the
   key. Use the same PostgreSQL version for the drill.
4. Rehearse the exact transition on a fresh isolated restore containing both
   copies. Confirm the same evidence, run the 28 comparison again, initialize
   29 as below and verify both Rust checks plus permissions, private and
   reported replay views and gameplay after restart. Confirm the original
   recovery path still works. Retain the verified pre-upgrade backup.
5. Schedule a short maintenance window. Fence new connections, drain all
   writers and stop competing jobs and automatic rollouts. Secure a final
   recovery point covering every acknowledged write. Recheck the evidence,
   native saves and backup coverage while fenced. Any changed digest requires
   fresh comparison and rehearsal. Never substitute a new digest just to
   unlock the migration.
6. Run the reviewed 29 image's `/usr/local/bin/trace7-init` once with the
   owner `DATABASE_URL`, `GAME_RUNTIME_ROLE` and the verified digest in
   `GAME_VERIFIED_RECORDINGS`. Leave `PUBLIC_ORIGIN` unset. Supply the digest
   only to this one initializer. It locks the tables, checks the source
   structure, conversion coverage and fingerprint, and commits retirement
   with the ledger stamp. Unexpected dependencies abort the transaction.
   Never force a drop or bypass the lease.
7. Confirm version and minimum 29, absence of the five retired tables and
   the expected role grants. The application can read `archived_matches`
   and `native_archives` and can update only `claimed_name`, `abandoned` and `replay_links`
   on the latter. Keep archive bytes immutable. Run the following checks
   using the restricted runtime login and the selected 29 image.

```sh
trace7-server --check-saves
trace7-server --check-archives
```

The archive check requires managed `PUBLIC_ORIGIN` and `GAME_MULTI_ACTIVE=1`.
It verifies authenticated recordings, retained steps, reports and frame
ancestry. It no longer compares with source rows. Require both commands to
succeed, zero blocked saves and matching archive counts. Start only 29-capable
replicas. Verify readiness, signing continuity, a saved-hand reconnect and
restricted replay access before reopening traffic. Confirm a new encrypted
backup and restore of 29, then resume rolling updates for compatible releases.

If initialization fails, inspect the committed ledger and original data before
choosing a recovery path. Older images cannot use schema 29. After commit,
prefer a compatible forward fix. A return to 28 requires a coordinated restore
with writers fenced and every subsequent write accounted for. Never restore
an older snapshot over newer progress or discard the pre-upgrade backup.

## Deployment prerequisites

Use the image’s default command for the game container, with the runtime
login’s `DATABASE_URL`, `PUBLIC_ORIGIN` and, for replicas, `GAME_MULTI_ACTIVE=1`.
The [release client](push_release.py) checks the external command overrides
before selecting a digest and again when confirming it. Readiness requires
all requested replicas on the selected image, with at least one replica.

For a standalone Linux installation, the [systemd unit](netrunner.service)
expects the same server binary in `/usr/local/bin` and runs it from
`/srv/netrunner/game`. Install the browser build, translations, release notes,
media manifest and local media there. Keep the release tree read-only and
run the owner initializer separately. See the [host security checklist](../SECURITY.md).
