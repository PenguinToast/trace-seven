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

The separate `netrunner-integration:ci` image retains the TypeScript reference
suite and the external Node test client. The [release workflow](../../.github/workflows/production.yml)
runs the suite against disposable PostgreSQL and leaves two guests at
pending Corp decisions on the reference server. It checks that a running
writer blocks the upgrade, stops both reference servers, then exercises
the initializer on empty and existing databases. After a dry run, two
Rust replicas start with both games still in TypeScript storage.
The first guest's reconnect transfers one game. The online backfill
transfers the other and archives both. CI repeats the jobs and verifies
the recordings. The [probe](check-native.mjs) verifies each hand and
submits a move using a fresh Rust offer. It also checks proxy admission, served
CSP hashes, media redirects, WebSocket login and a new game reopened on
a second replica. The synthetic credentials stay in the test shell and
stdin pipes. The workflow reruns the initializer with both restricted
replicas holding their shared leases.

The `native-tests` target also runs the Rust server, database and archive
unit tests and frozen recording checks. The deployment controller accepts
only Rust command overrides. Run `/usr/local/bin/trace7-init` with the
owner's database URL and `GAME_RUNTIME_ROLE` in the initializer. Leave
`PUBLIC_ORIGIN` unset there. The application uses the restricted login.
Keep normal rolling updates enabled for additive migrations.

Schema 27 fenced earlier writers. Keep the original signing key and
preserve new writes when planning a rollback. Older TypeScript images
cannot serve the current database.

## Online upgrade from schema 27

Before applying [migration 28](../rust/database/sql/native_archives.sql),
verify a schema 27 restore including the signing key. Check disk headroom
for both copies and WAL. Include `native_archives` in backup verification
and [storage sampling](../monitoring/README.md#storage-checks-during-the-rust-rollout)
for schema 28 and later. Earlier backups lack this table.

Use an ordinary rolling update. The owner initializer adds the archive
table and grants the game login `SELECT` and `INSERT` while the previous
Rust runtime can still serve. Verify version 28 with minimum runtime 27
and a fresh storage sample. The migration leaves the source records in
place. An empty archive table immediately after installation is expected.

Run these jobs serially using the **same digest** and restricted database
login as the ready game. Supply only `DATABASE_URL`, `PUBLIC_ORIGIN` and
`GAME_MULTI_ACTIVE=1`. The online commands take the shared writer lease
and require a completed room bootstrap. Rehearse on an isolated restore
first. Track database space, WAL, job memory, latency and errors.

```sh
trace7-server --check-legacy
trace7-server --backfill-active
trace7-server --check-legacy
trace7-server --check-saves
trace7-server --backfill-archives
trace7-server --check-archives
```

Retry contested games and require zero eligible, blocked or missing
records. The active job uses the same locks and validation as resume.
The [archive job](../rust/server/src/native/recordings/backfill.rs)
retains raw match and room documents, seats, puzzle editions, decision
memory and every branch, including tombstones. It verifies the converted
Postcard frames, authenticates each recording and compares it with a
database readback. A duplicate must match exactly. Closed rooms remain
historical. Playback-only games never acquire invented playable states.

Each comparison has a per-record snapshot. A later signup, Heist change
or report pin can make an earlier comparison stale. The server checks
access against the current seats and grants before opening an archive.
It uses the original frames for games awaiting conversion or with changed
metadata. An invalid signature stops playback. Retain the originals until
a final synchronized comparison, permission checks and a verified restore
of both copies. Stop on any discrepancy. Never use the offline importer
with live writers.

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
