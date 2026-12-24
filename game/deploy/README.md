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
at a pending decision on the reference server. It checks that a running
writer blocks the upgrade, stops both reference servers, then exercises
the initializer on empty and existing databases. After a dry run, two
Rust replicas start with the guest's game still in TypeScript storage.
The first authenticated reconnect transfers it. The workflow checks the
resulting saves and reruns the optional importer.
The [probe](check-native.mjs) verifies the hand and submits the guest's
first move using a fresh Rust offer. It also checks proxy admission, served
CSP hashes, media redirects, WebSocket login and a new game reopened on
a second replica. The synthetic credentials stay in the test shell and
stdin pipes. The workflow reruns the initializer with both restricted
replicas holding their shared leases.

## First cutover from TypeScript

Rust [converts solo games on first resume](../rust/README.md#existing-live-games).
The first release needs one short writer handoff. **No bulk save import is
required.** Even at one desired replica, a rolling replacement can route
new connections to Rust while an old TypeScript socket still submits moves.

### Before publishing main

* Keep `TRACE7_DEPLOY_ENABLED` disabled until the operator is ready. A
  manual `mirror_only` run builds and tests the rehearsal image. Record
  the commit and digest. Check the actual release digest separately,
  since each run embeds its own release number.
* Run `trace7-server --check-legacy` with read-only access while TypeScript
  is serving. Investigate blocked games. Rehearse the switch on a restored
  copy and [resume a pending guest decision](check-native.mjs). Verify a
  fresh move and reconnect. Keep the database and signing key together.
* In infrastructure, include `native_matches`, `native_steps`, `native_rooms`
  and `native_bootstrap` in restore and monitoring checks. Allow for their
  heaps and TOAST relations in the tuple sampler and `trace7-probes`.
  Accept both pre-switch and current backups. Verify the restored key
  without printing it. Check dashboards and scrape health.
* Arrange a one-time stop-before-start deployment of the game. Pre-pull
  the image if possible. Keep PostgreSQL, the release controller and
  admission guard running. The default surge rollout cannot complete
  this first switch because the initializer must acquire the old writer's
  lease before Rust can become ready.

### Transfer and activation

Once rehearsal passes, enable the deploy gate for a manual production run
on the same main commit with `first_cutover=true` and `mirror_only=false`.
Keep main stable. Wait for **Wait for the TypeScript writer handoff** after
the mirror and CDN checks. This read-only step gives the operator 480 seconds
to complete steps 1 and 2. A timeout leaves release intent unchanged.
Check the actual mirror digest before draining. Stage the new commands
only after verifying that the old pod has exited. This releases the hold.
The next step uses a fresh token and checks the commands again.

1. Confirm a recoverable backup and pause automatic restarts of the old
   game. Drain the game and wait for the TypeScript pod to terminate.
   Keep the game at zero replicas while changing commands and image
   selection if the infrastructure controller applies them separately.
2. Set the `init-schema` command to `["/usr/local/bin/trace7-init"]`. Give
   only this container the owner's `DATABASE_URL` and `GAME_RUNTIME_ROLE`.
   Keep `PUBLIC_ORIGIN` unset there. Use the default command for `game`
   or set `["/usr/local/bin/trace7-server"]`. Clear both argument lists.
   Keep the unprivileged game login and `GAME_MULTI_ACTIVE=1`.
3. Activate the tested release through the controller. Confirm the same
   selected digest for both containers and start one replica. The
   [release client](push_release.py) allows 480 seconds for readiness.
   The initializer applies additive migration 26 and takes an exclusive
   writer lease for migration 27. A live old writer blocks the upgrade.
   Wait for it to exit and retry. Never bypass this check.
4. Verify health, guest resume, a saved move after reconnect, private
   replay access and lobby discovery. The first boot transfers waiting
   and active multiplayer tables. Solo games still awaiting first resume
   are expected in the inventory. Restore ordinary rolling updates for
   subsequent Rust releases.

Before migration 27 commits, the managed TypeScript runtime can still
start. After commit the schema rejects it, even if nobody has opened a
game. Prefer fixing the Rust service in place. Returning to TypeScript
would require restoring a consistent pre-switch backup, losing any newer
activity. There is no reverse replication.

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
