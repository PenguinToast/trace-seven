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
runs the suite against disposable PostgreSQL, stops both reference servers,
then exercises the Rust initializer on an empty database and on the reference
schema. It starts two replicas of the release image with restricted credentials.
The [probe](check-native.mjs) checks proxy admission, served CSP hashes, media
redirects, WebSocket login, and a guest game created on one replica and
reopened on the other. The temporary credential stays in the pipe between
clients. The workflow also reruns the initializer while both servers hold
their shared leases.

## Deployment prerequisites

Before deploying this image, configure the external schema init container to
run `/usr/local/bin/trace7-init` with **no arguments**. Remove any old Bun
command and arguments. Supply the owner’s `DATABASE_URL` and the name of the
existing unprivileged login in `GAME_RUNTIME_ROLE` to that job only. Keep
`PUBLIC_ORIGIN` off the init job. The first Rust migration records version 26
and preserves the existing signing key. See the [migration ledger](../rust/database/sql/ledger.tsv).

Use the image’s default command for the game container, with the runtime
login’s `DATABASE_URL`, `PUBLIC_ORIGIN` and, for replicas, `GAME_MULTI_ACTIVE=1`.
No image publication updates external command overrides. Check the configured
commands and back up the database before rollout.

For a standalone Linux installation, the [systemd unit](netrunner.service)
expects the same server binary in `/usr/local/bin` and runs it from
`/srv/netrunner/game`. Install the browser build, translations, release notes,
media manifest and local media there. Keep the release tree read-only and
run the owner initializer separately. See the [host security checklist](../SECURITY.md).
