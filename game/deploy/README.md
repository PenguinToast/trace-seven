# Rust release and reference checks

Build from the repository root with the release media available.

```sh
docker buildx bake -f game/deploy/ci.hcl integration-ci native
```

The `native` Bake target builds the Dockerfile’s default `runtime` as
`netrunner-native:ci`. It starts `/usr/local/bin/trace7-server` as UID 1000,
binds to loopback and uses the read-only R2 redirect index. The HTTPS proxy
must share that network namespace. Node builds the browser and verifies its
opening script and style against the [reviewed pins](../rust/assets/browser.json).
The release contains neither a JavaScript runtime nor the offline media catalog.

The separate `netrunner-integration:ci` image retains the TypeScript reference
suite and the external Node test client. The [release workflow](../../.github/workflows/production.yml)
runs the suite against disposable PostgreSQL and leaves a guest's Corp hand
at a pending decision on the reference server. It stops both reference
servers, tests the Rust initializer on an empty database and the upgraded
schema and rehearses the transfer. A public server must refuse to start
after the dry run, while the legacy game is still pending. The workflow
then commits the transfer and checks the resulting saves.
The [probe](check-native.mjs) verifies the hand and submits the guest's
first move using a fresh Rust offer. It also checks proxy admission, served
CSP hashes, media redirects, WebSocket login and a new game reopened on
a second replica. The synthetic credentials stay in the test shell and
stdin pipes. The workflow reruns the initializer with both restricted
replicas holding their shared leases.

## First cutover from TypeScript

The regular release workflow changes image digests. It does not change
external commands, stop old writers or copy active games. Schedule the
first transfer separately. See the [transfer guide](../rust/README.md#existing-live-games)
for supported games, consent checks and recovery limits.

### Before publishing main

* Keep `TRACE7_DEPLOY_ENABLED` disabled until the operator is ready for the
  cutover. A manual `mirror_only` run builds and tests the rehearsal image
  without changing the deployment. Record its commit and digest. Check the
  digest selected by the actual release separately, since each run embeds
  its own release number.
* In the infrastructure repository, extend restore verification to include
  `native_matches`, `native_steps` and `native_rooms` after migration 26.
  Verify that the restored signing key works without printing it. Update
  the deployed tuple statistics SQL, backup sampler and monitoring exporter
  together. Accept databases before and after migration. Allow for three
  more heaps and their TOAST relations in the `trace7-probes` sample limit.
  Check scrape health and the game dashboards after enabling the new rows.
* Prepare a game-only replica hold. Keep PostgreSQL, the release controller
  and admission guard available. Rehearse the hold and the return to service
  with the controller running.

### Transfer and activation

1. Run the candidate's `trace7-server --check-legacy` on a read-only
   session before scheduling downtime. Investigate every blocked game.
   Rehearse the remaining steps on a restored copy of the store and
   verify that a pending choice survives reconnect and can be submitted.
2. Drain traffic, stop **all** TypeScript and Rust writers and prevent
   automation from restarting them. Confirm the freeze, then back up the
   database and signing key together. Keep the old image and configuration
   available. A rolling update across the two writer implementations can
   create divergent histories.
3. Run the candidate's `/usr/local/bin/trace7-init` with no arguments.
   Supply the schema owner's `DATABASE_URL` and the existing unprivileged
   login name in `GAME_RUNTIME_ROLE` to this job only. Keep `PUBLIC_ORIGIN`
   unset. The [migration ledger](../rust/database/sql/ledger.tsv) includes
   the native tables and preserves the existing signing key.
4. Use the runtime login on a local PostgreSQL socket or loopback
   connection with `PUBLIC_ORIGIN` and `GAME_MULTI_ACTIVE` unset. Run
   `trace7-server --check-active` and require zero blocked games. Then
   run `trace7-server --import-active` once and `trace7-server --check-saves`.
   Recheck `--check-legacy` on a read-only session. Require zero remaining
   eligible games. Keep writers stopped on failure. If commit status is
   uncertain, recheck the inventory before retrying.
5. While the workload is stopped, set the external `init-schema` command
   to `["/usr/local/bin/trace7-init"]`. Use the image default for `game`
   or set `["/usr/local/bin/trace7-server"]`. Clear both argument lists.
   Coordinate activating the tested digest with the external rollout
   controller. Complete the transfer checks before submitting release intent.
   Verify the selected digest in both containers before restoring the game
   replica count. The [release client](push_release.py) waits up to 480 seconds
   for readiness after selection. Confirm healthy replicas, guest access,
   replay privacy and a successful game resume.

Before the first native write to live games, a failed cutover can return
to the frozen source backup and old deployment. After play resumes, keep
native history authoritative. Restarting the TypeScript writer would
discard new progress. Stop traffic and repair the native service with the
current data and signing key.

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
