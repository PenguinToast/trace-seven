# Rust release checks

Build from the repository root with the release media available.

```sh
docker buildx bake -f game/deploy/ci.hcl browser-tests native-client native
docker buildx bake -f game/deploy/ci.hcl native-tests
```

The `native` Bake target builds the Dockerfile’s default `runtime` as
`netrunner-native:ci`. It starts `/usr/local/bin/trace7-server` as UID 1000,
binds to loopback and uses the read-only R2 redirect index. The HTTPS proxy
must share that network namespace. Node builds the browser and verifies its
opening script and style against the [reviewed pins](../rust/assets/browser.json).
The release contains neither a JavaScript runtime nor the offline media catalog.

The `browser-tests` target requires the log simulation, source checks,
browser build and packed media checks. The `gameplay` stage runs tests
that need no language packs in isolated workers. It records passing ruling
assertions and the translation keys observed in seat projections. Each worker
must produce a result. BuildKit keys this stage on its sources, tests,
dependencies, card data and mounted art. A change confined to components,
styles or language packs can reuse that work.

The browser build reads the result through a read-only mount from the
same build. It checks the test inventory, validates the observed keys
against the current translations, runs the UI and Heist name tests and checks the
combined assertions against the ruling index before generating the card
inspector. A local `npm run build` runs all the tests directly. Keep
tests that read language packs in `tests/ui/`. The separate
`netrunner-native-client:ci` image runs an external Node client. Neither
target starts the old TypeScript game server. Its media fixtures support
local and packed files only. Rust owns the hosted SQLite redirect path.

The release compiler uses four Cargo jobs with the workspace's optimized
profile and line tables. PostgreSQL tools are cached with the compiler
before copying Rust sources. The test build shares the Cargo cache and
limits concurrent harness builds to two to bound peak memory.
The compiler stages both executables under `/export/usr/local/bin/`.
Normalize timestamps on the files and every parent directory in the
export so identical binaries share one registry layer across rebuilds.
Keep the original Cargo and source timestamps in the builder cache.

The [build monitor](buildkit_diagnostics.py) samples private cache records
at the start of integration and again during publication. Compare the
record counts and MiB for `regular` layers, `source.local` snapshots and
`exec.cachemount` data with the previous run. Cargo can reuse its target
directory even after BuildKit has evicted a verified browser test layer.
The monitor omits build instructions, source paths and shared records.

The `native-tests` target runs the Rust server, rules, AI, view, Heist,
catalog, checkpoint, asset, database and archive suites. It starts PostgreSQL on
a private socket to exercise account claims, session revocation, games,
rooms, reports, puzzles, replay permissions and restart recovery. Keep
the private corpus, benchmarks and tests driven by external tools out of
that disposable database run.

The [release workflow](../../.github/workflows/production.yml) also runs
the packaged Rust executables against a separate PostgreSQL 16 database.

* The [upgrade fixture](upgrade-fixture.mjs) checks the original SQL
  against the ledger and installs migrations 1 through 28 in an empty
  database. PostgreSQL generates the disposable signing key.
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
node rust/checkHosted.mjs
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

## Routine rolling updates

Start the new game and verify its readiness before retiring the previous pod. Preserve the proxy path for established WebSockets and HTTP requests throughout the [application drain](../SERVING.md#changing-replicas-during-play). Readiness alone cannot show that an accepted command reached its player.

From `game/`, run `node rust/checkHosted.mjs` with the current release binaries and PostgreSQL tools. The isolated drill sends SIGTERM with a profile request still uploading and a player's decision crossing the restart notice. It checks the ordered replies, restart close, saved profile and exact receipt replay on the replacement. The [shutdown test](../rust/server/src/native/testdb/hosting/shutdown.rs) separately blocks a transaction while an idle peer reconnects.

Run [the browser handoff audit](../tests/audit/rollout.mjs) with the [responsive checks](../CHECKS.md#responsive-ui-checks). It delays the new greeting and watch reply, loses an acknowledgement, interrupts a profile read, keeps an unsent draft and submits lobby and spectator chat during the switch. Check both domains, the public guest WebSocket release, the writer's Ready receipt, browser errors and write rejections after promotion.

### Browser files during a rollout

The [publisher](publish_media.py) reads each digest-pinned image without starting it. It verifies the shell's main script, stylesheet and three module hashes, each module's main import and the 63 JSON hashes embedded in the main script. Keep [the file list](browser_files.py), the edge rules and the runner's retention parser in sync. An incomplete generation stops promotion.

Release 296 is the last image whose private manifest lacks optional downloads. The transition uses its verified Ready identity and checks its original media proof and bundle hashes. The new manifest also records that outgoing generation under `/previous/`. That prefix is private inventory metadata. Both generations use the normal public URLs. A retry reconstructs the same manifest even after Ready. Later releases use the 30-day public retention of browser files.

1. Install the updated retention parser and enable flat `/static/<sha256>.json` objects on both domains. Keep module and pack requests on the game until the first seed passes **Check candidate assets on both public CDNs**.
2. During **Verify pinned browser routes before promotion**, enable the edge rewrites for the supported module and pack names. This step allows 30 minutes for the initial switch. It verifies actual bytes, media types and caching through both domains, including numbered module retries and the outgoing generation. Leave the current game serving if the check fails.
3. Subsequent releases check the same paths before promotion without the transition wait. After promotion, pass the combined manifest to `check_public_media.py` to verify the live HTML, browser imports and sampled media together.

## Upgrade to schema 29

### Hosted rolling handoff

Release [294](https://github.com/PenguinToast/trace-seven/tree/c000222a3400a4b81adbbe5a57e0e3623ea38587/game/deploy/README.md#hosted-rolling-handoff)
handled the one-time transition from 28 to 29. The owner prepared and
verified a separate archive copy while the current writer kept serving.
During the overlap, both readers saw the same guest claims and Heist
progress. Only the new reader could change archived replay grants.

The current release requires schema 29 and rejects overlapping recording
stores. Keep older images and their matching database backups together.
To investigate a backup from the overlap, use the original handoff release
on an isolated restore. Never roll a running 29 store back to the old writer.
For a routine compatible release, keep the writer serving throughout the
rollout. The offline instructions below apply only to a pre-29 database
outside that hosted transition.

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
