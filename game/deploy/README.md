# Rust release checks

Build from the repository root after `./assets sync` and `./assets verify`.
See [private build inputs](../ASSETS.md) for access and recovery. Keep all source
credentials outside the Docker context and pass none to the build.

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

The `checked` stage type-checks the client, verifies the public message
catalogs, runs the synthetic board tests and checks the original art and
Heist names. The `native-assertions` stage runs the Rust suites and emits
fresh ruling declarations outside the Cargo cache. The browser builder
mounts the successful reports read-only. Every [required outcome](../tests/rulings/outcomes.json)
must have exactly one passing declaration for each of its parts. Missing
references and invalid exceptions fail the build. A local `npm run build` runs the three Rust
test binaries that own the declarations.

The `browser-tests` target also checks the compiled browser and packed
media. The separate `netrunner-native-client:ci` image runs an
[external Node client](check-native.mjs) against the packaged Rust server.
Rust handles the hosted SQLite redirect path.

The four parallel Bake targets share a read-only check of the filtered
context root. Without a common source selection, BuildKit can materialize
a separate 2.5 GiB checkout for each target. The check passes only an empty,
timestamp-normalized file to the media stage after export. Keep the
[context allowlist](Dockerfile.dockerignore) narrow. The decoder and export
still depend on their specific inputs. Compare completed context transfers
and free space at compilation when changing the build graph.

The release compiler uses four Cargo jobs with the workspace's optimized
profile and line tables. PostgreSQL tools are cached with the compiler
before copying Rust sources. The test build shares the Cargo cache and
limits concurrent compiler jobs to two to bound peak memory.

[Test selection](ci_native_tests.sh) includes all workspace unit harnesses
by default. It runs AI, sampling and rules separately so their unoptimized
test profiles apply only to the harnesses.
The server tests link the release AI, rules and view libraries. The server
package participates in dependency resolution for the three `--lib` runs
to keep features aligned. Only the main invocation runs its binary tests.
The archive suite enables repacking, so the archive reader and its live
and network dependents have separate test artifacts. The archive decoder
stays optimized for the frozen replay corpus.

After `--no-run`, three workers run the unit and recovery suites. Once
the browser has its ruling index, two PostgreSQL workers exercise the
build using its real home page. Both use the same package selections and
cache. CI checks the database test count and required fixtures. Each stage
captures its own wire samples for the browser contract check.
The compiler stages both executables under `/export/usr/local/bin/`.
Normalize timestamps on the files and every parent directory in the
export so identical binaries share one registry layer across rebuilds.
Keep the original Cargo and source timestamps in the builder cache.

Keep the [Rust image](https://hub.docker.com/v2/repositories/library/rust/tags/1.100.1-bookworm)
tag and digest in the [Dockerfile](Dockerfile) in sync with [mise.toml](../../mise.toml)
and [mise.lock](../../mise.lock). The [compiler helper](ci_kache.py) checks
`rustc --version` and verifies the locked Linux [Kache release](https://github.com/kunobi-ninja/kache/releases/tag/v2.5.1)
by SHA-256 before extraction. A compiler upgrade invalidates affected
artifacts automatically. Keep the existing SSD mounts and Cargo target.

Release and test compilation use the [local cache settings](../rust/kache.toml)
with a 512 MiB soft limit in `/build/kache`, beside `/build/target` in
the same locked mount. The limit excludes blocks shared with Cargo targets.
The [compiler wrapper](ci_kache.py) passes incremental units directly to
rustc so they share Cargo's existing dependency graph across builds.
Non-incremental dependencies use Kache. Keep incremental cleanup disabled
for the daemon, compiler and garbage collector. Kache 2.5.1 can otherwise
remove every unit's incremental data in the profile after a single build.
Its preserve mode would maintain a second directory. CI also disables remote
caching, incremental seeding, target cleanup and build script result caching.
Cargo reruns build scripts when their inputs change. Each stage reports the
number of incremental rustc calls separately from Kache's cache statistics.
Zero Kache requests can mean Cargo reused all dependencies and compiled
only incremental workspace crates. Measuring object reuse within a crate
requires a separate comparison. Each compile logs free space before and
afterwards. Below 16,896 MiB free, Cargo runs without Kache to leave room
for the 16 GiB reserve. Otherwise the helper runs garbage collection,
prints cache statistics and stops the daemon before releasing the mount.

The [build monitor](buildkit_diagnostics.py) samples private cache records
at the start of integration and again during publication. Compare the
record counts and MiB for `regular` layers, `source.local` snapshots and
`exec.cachemount` data with the previous run. Cargo can reuse its target
directory even after BuildKit has evicted a verified browser test layer.
Buildx can round each size to four significant digits in decimal units.
Treat the MiB totals as estimates and use filesystem free space for capacity
decisions. The monitor flags unrecognized records and omits build instructions,
source paths and shared records.

The `native-tests` target runs the workspace unit suites, including command
handling, networking, entropy and chance, and the archive and live recovery
integration checks. It starts PostgreSQL on
a private socket to exercise account claims, session revocation, games,
rooms, reports, puzzles, replay permissions and restart recovery. Keep
the private corpus, benchmarks and tests driven by external tools out of
that disposable database run.

The same Bake target finishes with the offline [native board check](../tests/checkNativeViews.ts).
The Rust tests write compact, synthetic views to a new `TRACE7_WIRE_DIR`
outside the compiler cache and the temporary database. A separate Node
stage mounts the views read-only. It decodes live pushes and watch replies,
checks localized messages and receipt links, and renders the decision UI.
Missing seats, missing test families and skipped database captures fail
the build. Neither the test data nor the Node dependencies ship with the game.

The [release workflow](../../.github/workflows/production.yml) also runs
the packaged Rust executables against a separate PostgreSQL 16 database.

* The shipped initializer installs the [native schema](../rust/database/sql/baseline.sql)
  and [native summaries](../rust/database/sql/native_summary.sql)
  directly into an empty database. CI verifies the 30 migration stamps,
  the runtime floor, absence of the old recording tables and restricted grants.
* Two Rust replicas reopen synthetic guest games in both directions. The
  [probe](check-native.mjs) checks a pending Corp hand and submits a move
  with a fresh signed offer. It also checks proxy admission, CSP hashes,
  media redirects and WebSocket login. Guest credentials stay in pipes.
  CI repeats initialization with both replicas serving, verifies archives
  and checks playable saves.

From `game/`, build `trace7-init` and `trace7-server` in the same profile
and run the [local hosted drill](../rust/checkHosted.mjs) as an unprivileged
user with PostgreSQL tools on `PATH` and database variables unset.
Use a matching set of server and client tools, including `pg_dump` and
`pg_restore`. The drill restores a signed decision from a running game
and plays it on an independent database.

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

The [release client](push_release.py) retries individual Kubernetes reads
of the release intent and Deployment during asset publication, promotion,
Ready confirmation and registry pinning. A control-plane restart can leave
the game serving while these reads fail for most of a minute. For connection
timeouts, interrupted responses and transient HTTP failures, the client
waits 1, 2 and 4 seconds, then 8 seconds up to seven times. It starts no
retry after 65 seconds from the first failure or the original rollout
deadline, whichever comes first. Each failed attempt logs the resource,
attempt number and error class or HTTP status. Certificate, authorization
and validation errors stop the check immediately.

Read retries never reissue a token request, intent patch or receipt write.
If the game is serving but CI exhausts its attempts, check the selected
digest and pending receipt before retrying the failed job. The separate
Ready job must still confirm the live image and intent before retention.

Start the new game and verify its readiness before retiring the previous pod. Preserve the proxy path for established WebSockets and HTTP requests throughout the [application drain](../SERVING.md#changing-replicas-during-play). Readiness alone cannot show that an accepted command reached its player.

From `game/`, run `node rust/checkHosted.mjs` with the current release binaries and PostgreSQL tools. The isolated drill sends SIGTERM with a profile request still uploading and a player's decision crossing the restart notice. It checks the ordered replies, restart close, saved profile and exact receipt replay on the replacement. The [shutdown test](../rust/server/src/native/testdb/hosting/shutdown.rs) separately blocks a transaction while an idle peer reconnects.

Run [the browser handoff audit](../tests/audit/rollout.mjs) with the [responsive checks](../CHECKS.md#responsive-ui-checks). It delays the new greeting and watch reply, loses an acknowledgement, interrupts a profile read, keeps an unsent draft and submits lobby and spectator chat during the switch. Check both domains, the public guest WebSocket release, the writer's Ready receipt, browser errors and write rejections after promotion.

### Browser files during a rollout

The [publisher](publish_media.py) reads each digest-pinned image without starting it. It verifies both shells, the integrity and order of the catalog and game modules, the stylesheet, three optional modules, their main import and the 63 JSON pack hashes in the HTML. It checks the opening hashes and 12 release translation hashes against `public/manifest.json`. Keep [the file list](browser_files.py), the edge rules and the runner's retention parser in sync. An incomplete generation stops promotion.

Install the retention parser that accepts the complete 81-file generation before deploying it. The catalog and release translations use flat `/static/` URLs. Keep support for the older 2-file and 68-file generations and the historical 68+68 bridge. Keep the older hashes available through the normal retention window.

New JS, CSS and JSON objects allow negotiated compression. All other media retain `no-transform`. Accept both cache policies for existing browser files so a deployment never needs to overwrite a live key or purge a cache. Use identity requests for size and SHA-256 checks. After rollout, request a new script with `Accept-Encoding: gzip, br, zstd` on both game domains. Check the content encoding and compare the decoded SHA-256 to the URL.

### Public asset verification

The publisher sends the full SHA-256 with each conditional public PUT.
After creation or a precondition conflict it checks the stored checksum,
size, ETag, media type and cache policy with HEAD. Only an older object
without a stored SHA-256 requires downloading and hashing its body.
A conflicting checksum or metadata mismatch stops the release.

On a retry, the workload and intended release may already point to the same
candidate. The last confirmed Ready receipt identifies a verified manifest
even in that case. Its objects can skip individual requests when the current
listing matches the expected key, size and ETag. Registering a candidate
before uploads finish cannot certify its own objects. No backfill is needed.

CI preloads the pinned Skopeo image during the media handoff. The planner
lists public objects while verifying the release image and private manifests.
The registry copy waits for the tool and an accepted plan on deployment
runs. Publication checks a fresh inventory after uploads. Each round of CDN
checks probes both domains concurrently, preserving request order on each
connection. Both must pass before promotion.

Release 296 is the last image whose private manifest lacks optional downloads. The transition uses its verified Ready identity and checks its original media proof and bundle hashes. The new manifest also records that outgoing generation under `/previous/`. That prefix is private inventory metadata. Both generations use the normal public URLs. A retry reconstructs the same manifest even after Ready. Later releases use the 30-day public retention of browser files.

1. Install the updated retention parser and enable flat `/static/<sha256>.json` objects on both domains. Keep module and pack requests on the game until the first seed passes **Check candidate assets on both public CDNs**.
2. During **Verify pinned browser routes before promotion**, enable the edge rewrites for the supported module and pack names. This step allows 30 minutes for the initial switch. It verifies actual bytes, media types and caching through both domains, including numbered module retries and the outgoing generation. Leave the current game serving if the check fails.
3. Subsequent releases check the same paths before promotion without the transition wait. After promotion, pass the combined manifest to `check_public_media.py` to verify the live HTML, browser imports and sampled media together.

## Native database recovery

The [initializer](../rust/database/src/native/schema/managed.rs) installs
schema 30 directly in an empty database. It seeds the official puzzle catalog
and creates a random signing key. A complete standalone store can be adopted
under an exclusive writer lease. A current managed database keeps serving
during validation. Rechecking the [ledger](../rust/database/sql/ledger.tsv)
and grants preserves existing keys.

On schema 29, run the new `trace7-init` before admitting the new server.
The online upgrade keeps the minimum runtime at 29. It adds a nullable
summary column and a write trigger with a 150 ms lock timeout. After commit
it fills missing summaries in batches of 128, skipping locked games and
revisiting them. If interrupted or blocked, rerun the initializer. The old
writer can keep serving. A new writer checks the trigger and refuses an
incomplete fill. Keep schema 30 on rollback.

Restore an encrypted backup into an isolated database. Check the recorded
schema, both signing keys, accounts, archive counts, puzzle data, reports,
permissions, receipts and active saves against the recovery inventory. On
schema 29 or 30, run `trace7-init` as owner after that comparison, then use
the restricted runtime login for both checks below. The archive check
requires managed `PUBLIC_ORIGIN` and `GAME_MULTI_ACTIVE=1`.

```sh
trace7-server --check-saves
trace7-server --check-archives
```

Require zero blocked saves and matching archive counts. Verify a saved-hand
reconnect, private replay access and reported branches. Reconcile all newer
writes before restoring a recovery copy to service.

### Older backups

The current initializer rejects pre-29 ledgers, partial stores and original
recording tables. Keep older images with their verified backups. Recover a
pre-29 copy in isolation using its matching release. Preserve the original
backup, permissions and signing keys. Compare puzzle snapshots separately.

* Use the [schema 28 converter](https://github.com/PenguinToast/trace-seven/tree/b3b5a4f847af8363683c597925762f1fa344d2fc/game/rust)
  for the original playable saves and historical recordings. Resolve every
  blocked or divergent record. Check the retained branches and tombstones.
* For a snapshot from the production overlap, follow the
  [release 294 handoff](https://github.com/PenguinToast/trace-seven/blob/e4fa1f8a4bb7c3ce829a0b7a81874d517c6153ce/game/deploy/README.md#hosted-rolling-handoff).
  For a separate pre-29 installation, use the
  [pinned offline initializer and recovery drill](https://github.com/PenguinToast/trace-seven/blob/54ebad089cee714fc894c616a53de817408a99b0/game/deploy/README.md#offline-initializer)
  on the isolated copy. Never bypass its verification or stamp a ledger by hand.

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
