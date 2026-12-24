# syntax=docker/dockerfile:1
FROM oven/bun:1.4.4-slim@sha256:1846adf22496bd711036aae8be147e57bdebbaea2e5264e3e0b5af1db187d9a4 AS bun

FROM node:22-bookworm-slim AS base
WORKDIR /srv/netrunner/game

FROM base AS dependencies
COPY --link game/package.json game/package-lock.json ./
RUN --mount=type=cache,id=netrunner-npm,target=/root/.npm \
    npm ci --ignore-scripts --no-audit --no-fund

FROM dependencies AS production-dependencies
RUN npm prune --omit=dev --ignore-scripts --no-audit --no-fund --offline

FROM dependencies AS source
# Keep shared fixtures and helpers here. A new test case should not invalidate
# the log audit or catalog, and a check script should not rebuild the browser.
COPY --link --exclude=public --exclude=data/faceArchive --exclude=deploy --exclude=server --exclude=server.ts --exclude=rust \
    --exclude=tests/**/*.test.ts --exclude=tests/audit/logGames.ts \
    --exclude=tests/checkProgressSchema.mjs --exclude=tests/checkEffects.mjs \
    --exclude=tests/checkDecisionPanel.ts --exclude=tests/checkLanguages.ts \
    --exclude=tests/recovery --exclude=tests/server --exclude=tests/media game/ ./

# Catalog imports can change without changing any published paths. Share
# the browser's sources and key the expensive export on the resulting list.
FROM source AS catalog
COPY --link game/server/mediaManifest.ts ./server/
COPY --link game/server/printDetails/stockZoom.ts ./server/printDetails/
COPY --link game/deploy/media-paths.mjs ./deploy/
RUN --network=none node --experimental-strip-types deploy/media-paths.mjs /tmp/media-paths.json

FROM base AS decoder
COPY --link game/server/mediaManifest.ts game/server/archiveFaces.ts ./server/
COPY --link game/deploy/stage-media.mjs ./deploy/

FROM decoder AS media
# Keep the verification key in this intermediate layer only. Changing the
# decoder invalidates it. The mutable SSD cache never supplies media bytes.
RUN --network=none head -c 32 /dev/urandom > /tmp/media-key
COPY --link --from=catalog /tmp/media-paths.json /tmp/media-paths.json
RUN --network=none --mount=type=bind,source=game/public,target=/srv/netrunner/game/public \
    --mount=type=bind,source=game/data/faceArchive,target=/srv/netrunner/game/data/faceArchive \
    --mount=type=bind,source=library/art/objects,target=/srv/netrunner/library/art/objects \
    --mount=type=cache,id=trace7-faces,target=/verified,sharing=locked \
    node --experimental-strip-types deploy/stage-media.mjs /tmp/media-paths.json /export /verified/faces /tmp/media-key

# Generate the small origin lookup from exactly the manifest sent to CI.
FROM media AS redirects
COPY --link game/deploy/build-redirects.mjs ./deploy/
RUN --network=none node --experimental-strip-types deploy/build-redirects.mjs /export

# These checks and the browser build can run in parallel. Editing a server
# route does not invalidate the browser bundle or its in-process rules tests.
FROM source AS checked
COPY --link game/tests/audit/logGames.ts ./tests/audit/
# Reserve four of the six build cores for the concurrent Node rules suite.
RUN TRACE7_AUDIT_WORKERS=2 npm run audit:log
COPY --link game/server.ts ./
COPY --link game/server/ ./server/
COPY --link game/tests/ ./tests/
# Check the same stage inputs locally and in CI without invalidating the
# media export or browser build when the packaging check changes.
COPY --link game/deploy/ ./deploy/
COPY --link game/rust/asset-config.ts ./rust/
COPY --link game/rust/assets/browser.json ./rust/assets/
# The voice check reads the recorded clips. Other static files are runtime inputs.
RUN --mount=type=bind,source=game/public/voice,target=/srv/netrunner/game/public/voice \
    npm run check && node --test deploy/test-stage-media.mjs

FROM catalog AS browser
COPY --link --exclude=recovery --exclude=server --exclude=media --exclude=audit/logGames.ts \
    --exclude=checkProgressSchema.mjs --exclude=checkEffects.mjs \
    --exclude=checkDecisionPanel.ts --exclude=checkLanguages.ts game/tests/ ./tests/
COPY --link game/rust/asset-config.ts ./rust/
COPY --link game/rust/assets/browser.json ./rust/assets/
COPY --link --from=media /export/media-manifest.json /tmp/trace7-media-manifest.json
COPY --link game/public/trace-seven.webmanifest ./public/
COPY --link library/raw/netrunnerdb-cards.json library/raw/netrunnerdb-rulings.json ../library/raw/
COPY --link reference/rulings-index.json ../reference/
# The catalog test checks each printed face against the source archive. Both
# test runners need to see it, but no build or release layer needs to own it.
RUN --mount=type=bind,source=library/art/objects,target=/srv/netrunner/library/art/objects \
    TRACE7_STAGED_MEDIA=/tmp/trace7-media-manifest.json npm run build

FROM browser AS build
# Keep the reference engine checks under Bun, isolating temporary card definitions.
RUN --mount=type=bind,from=bun,source=/usr/local/bin/bun,target=/usr/local/bin/bun \
    --mount=type=bind,source=library/art/objects,target=/srv/netrunner/library/art/objects \
    bun test --no-env-file --no-install --isolate tests/ai tests/engine tests/heist tests/rulings

FROM bun AS reference-files
WORKDIR /srv/netrunner/game
# Start Bun directly. An obsolete Node command must not silently run Bun
# with Node flags via the upstream image's entrypoint or fallback symlink.
ENTRYPOINT []
RUN rm /usr/local/bun-node-fallback-bin/node
ENV NODE_ENV=production BUN_RUNTIME_TRANSPILER_CACHE_PATH=0 TRACE7_MEDIA_MODE=r2
COPY --link --from=production-dependencies /srv/netrunner/game/node_modules ./node_modules/
RUN ! command -v node && test ! -e node_modules/ws
COPY --link game/public/privacy.html game/public/join-alerts.js ./public/
COPY --link --from=redirects /export/media-redirects.sqlite /export/media-manifest.sha256 ./
COPY --link --exclude=faceArchive --exclude=stockDigests.json game/data/ ./data/
COPY --link game/ai/ ./ai/
COPY --link --exclude=bench.ts game/heist/ ./heist/
COPY --link game/engine/ ./engine/
COPY --link game/puzzles/ ./puzzles/
COPY --link game/story/ ./story/
# Keep the reference server on published files, without offline card renderers.
COPY --link --exclude=systemArt.ts --exclude=archiveFaces.ts --exclude=historicalArt.ts --exclude=frameColor.ts --exclude=printDetails --exclude=rebootCorpFrame.ts --exclude=rebootRunnerFrame.ts --exclude=reprintEmblem.ts --exclude=*PrintFrame.ts --exclude=printFrame.ts --exclude=reprintFrame.ts --exclude=overdrive.ts --exclude=overdriveGlyphs.json --exclude=overdriveMotion \
    --from=checked /srv/netrunner/game/server/ ./server/
COPY --link game/ui/cards/cardArt.ts ./ui/cards/
COPY --link game/ui/i18n/messages.ts game/ui/i18n/lobby.ts ./ui/i18n/
# New shared modules belong in the reference tests automatically. Leave out the
# browser catalog and standalone simulation and analysis tools.
COPY --link --exclude=browserPrintings.ts --exclude=fuzz.ts --exclude=league.ts \
    --exclude=metrics.ts --exclude=policyEval.ts --exclude=selfplay.ts game/package.json game/*.ts ./
COPY --link --from=build /srv/netrunner/game/public/game.js /srv/netrunner/game/public/game.css \
    /srv/netrunner/game/public/index.html /srv/netrunner/game/public/manifest.json /srv/netrunner/game/public/rulings.json \
    /srv/netrunner/game/public/site.webmanifest ./public/
COPY --link --from=build /srv/netrunner/game/public/pages/ ./public/pages/
COPY --link --from=build /srv/netrunner/game/public/packs/ ./public/packs/

# Stamp the reference manifest separately so that the release number and
# commit do not invalidate the offline tests of the same files.
FROM reference-files AS reference
ARG GAME_RELEASE_NUMBER=0
ARG GAME_COMMIT_SHA
ENV GAME_RELEASE_NUMBER=${GAME_RELEASE_NUMBER} GAME_COMMIT_SHA=${GAME_COMMIT_SHA}
RUN bun --no-env-file --no-install -e 'import { version } from "./version.ts"; \
    const path = "public/manifest.json"; const manifest = await Bun.file(path).json(); \
    await Bun.write(path, JSON.stringify({ ...manifest, version }, null, 2))'
USER 1000:1000

# Reference tests also provide an external Node client for the Rust image.
FROM reference-files AS integration-ci
USER 1000:1000
# The reference file handler must start without the offline manifest.
RUN --network=none test ! -e media-manifest.json && bun --no-env-file --no-install -e 'import "./server/files.ts"'
ENV TRACE7_MEDIA_MODE=packed
COPY --link --from=media /export/media-manifest.json ./media-manifest.json
# Server tests share fixtures and helpers with the rules and engine tests.
COPY --link game/tests/ ./tests/
COPY --link game/deploy/check-native.mjs game/deploy/upgrade-fixture.mjs ./deploy/
COPY --link game/rust/database/native.sql ./rust/database/
COPY --link game/rust/database/sql/native_bootstrap.sql game/rust/database/sql/native_archives.sql game/rust/database/sql/ledger.tsv ./rust/database/sql/
COPY --link --from=base /usr/local/bin/node ./tests/server/node
# Both HTTP test clients have the complete catalog offline. They stage
# requested objects in RAM without shadowing the packaged server or bundles.
# Exercise recovery and trace export with the reference runtime and packaged
# dependencies. These tests need no database.
# A complete Heist history cold-loads and plays 167 prefixes in one test.
RUN --network=none --mount=from=decoder,source=/srv/netrunner/game/deploy,target=/sources/game/deploy \
    --mount=from=decoder,source=/srv/netrunner/game/server,target=/sources/game/server \
    --mount=type=bind,source=game/public,target=/sources/game/public \
    --mount=type=bind,source=game/data/faceArchive,target=/sources/game/data/faceArchive \
    --mount=type=bind,source=library/art/objects,target=/sources/library/art/objects \
    --mount=type=tmpfs,target=/srv/netrunner/game/media-objects \
    export TRACE7_PACKED_SOURCE=/sources/game && \
    ./tests/server/node --experimental-strip-types --test ./tests/media/*.test.ts && \
    bun test --no-env-file --no-install --isolate --timeout 30000 ./tests/server/position.test.ts \
    ./tests/server/priorOutcomes.test.ts ./tests/server/printedRules.test.ts \
    ./tests/server/fundingRecovery.test.ts ./tests/server/decisionOrder.test.ts \
    ./tests/server/obligations.test.ts ./tests/server/continuations.test.ts ./tests/server/frozenPositions.test.ts \
    ./tests/server/tracing.test.ts ./tests/media/*.test.ts
# Integration clients decode recordings and compute the browser's scorecard.
COPY --link game/ui/table/replayFile.ts game/ui/table/importReplay.ts game/ui/table/matchStats.ts ./ui/table/
# Start Skirmish with the same preset selection as the browser.
COPY --link game/ui/practiceRules.ts game/ui/liveMessages.ts ./ui/
# Keep npm ws private to the integration clients.
COPY --link --from=dependencies /srv/netrunner/game/node_modules/ws/ ./tests/server/node_modules/ws/
# Use this stamped image only for the reference tests and external client.
COPY --link --from=reference /srv/netrunner/game/public/manifest.json ./public/
ARG GAME_RELEASE_NUMBER=0
ARG GAME_COMMIT_SHA
ENV GAME_RELEASE_NUMBER=${GAME_RELEASE_NUMBER} GAME_COMMIT_SHA=${GAME_COMMIT_SHA}
RUN --network=none bun --no-env-file --no-install -e 'import { version } from "./version.ts"; \
    if ((await Bun.file("public/manifest.json").json()).version !== version) throw Error("Stale reference manifest")'

# Buildx supplies this context only for deployments. Inventory changes must
# not invalidate the media stage, the offline tests or the production image.
FROM scratch AS media-inventory
FROM python:3.12-slim-bookworm@sha256:44cf1793efa7c7a476bb0f2cff81443f4a072c90c1cb127e2924933daa3e8c64 AS handoff
WORKDIR /srv/netrunner/game
COPY --link --from=decoder /srv/netrunner/game/server/ ./server/
COPY --link game/deploy/stream-media.mjs game/deploy/stage-media.mjs ./deploy/
COPY --link game/deploy/media_handoff.py game/deploy/media_limits.py game/deploy/bundle_image.py game/deploy/check_public_assets.py ./deploy/
RUN --network=none --mount=from=media,source=/export,target=/export \
    --mount=from=media-inventory,target=/inventory \
    --mount=from=base,source=/usr/local/bin/node,target=/usr/local/bin/node \
    --mount=type=bind,source=game/public,target=/srv/netrunner/game/public \
    --mount=type=bind,source=game/data/faceArchive,target=/srv/netrunner/game/data/faceArchive \
    --mount=type=bind,source=library/art/objects,target=/srv/netrunner/library/art/objects \
    python3 -B deploy/media_handoff.py /export /handoff /inventory

FROM scratch AS media-export
COPY --from=handoff /handoff/ /

# Version the release browser separately from the reference server and tests.
FROM browser AS native-site
ARG GAME_COMMIT_SHA
RUN --network=none node --experimental-strip-types --input-type=module -e '\
    import { readFileSync, writeFileSync } from "node:fs"; \
    import { version } from "./version.ts"; \
    const path = "public/manifest.json"; \
    writeFileSync(path, JSON.stringify({ ...JSON.parse(readFileSync(path)), version }, null, 2))'

FROM rust:1-bookworm AS native-compiler
WORKDIR /srv/netrunner/game
RUN apt-get update && apt-get install -y --no-install-recommends libsqlite3-dev pkg-config rsync \
    && rm -rf /var/lib/apt/lists/*
# The compiler consumes the reviewed browser allowlist and SQL directly.
COPY --link --exclude=asset-config.ts --exclude=archive/tests --exclude=live/tests game/rust/ ./rust/
COPY --link game/engine/cardPool2026.json ./engine/
COPY --link game/heist/corpLists.json game/heist/runners.json ./heist/
COPY --link game/puzzles/catalog.json game/puzzles/expansion.json ./puzzles/
COPY --link game/data/*.json ./data/
# Cargo checks file timestamps. Update the cached sources by content so a
# branch switch or an older archive can't reuse an out-of-date executable.
# Keep target/ outside the mirrored tree, including incremental release data.
ARG TARGETARCH
ARG CARGO_BUILD_JOBS=2
RUN --mount=type=cache,id=trace7-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=trace7-native-${TARGETARCH},target=/build,sharing=locked \
    rsync --recursive --checksum --delete ./ /build/game/ && \
    cargo build --manifest-path /build/game/rust/Cargo.toml --target-dir /build/target \
        --locked --release -p trace7-server -p trace7-database --bin trace7-server --bin trace7-init \
        --features trace7-server/native-push,trace7-server/native-metrics && \
    install -D -t /export /build/target/release/trace7-server /build/target/release/trace7-init

# Exercise the same feature set on every release, including the migration
# ledger and frozen replay corpus. Reuse optimized dependencies and skip
# optimizing the server test harness. The shipped binary is already built.
FROM native-compiler AS native-tests
RUN apt-get update && apt-get install -y --no-install-recommends postgresql-15 \
    && rm -rf /var/lib/apt/lists/*
COPY --link game/rust/archive/tests/ ./rust/archive/tests/
COPY --link game/rust/live/tests/recovery/ ./rust/live/tests/recovery/
COPY --link game/tests/recovery/positions.br game/tests/recovery/cases.json ./tests/recovery/
# These PostgreSQL fixtures ignore DATABASE_URL and use only the checkout's
# private socket. Keep all data temporary and reuse the compiled test binaries.
RUN --mount=type=cache,id=trace7-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=trace7-native-${TARGETARCH},target=/build,sharing=locked \
    --mount=type=tmpfs,target=/run/replay-tests \
    set -eu; \
    rsync --recursive --checksum --delete ./ /build/game/; \
    set -- cargo test --manifest-path /build/game/rust/Cargo.toml --target-dir /build/target \
        --locked --release -p trace7-server -p trace7-database -p trace7-archive \
        --config profile.release.package.trace7-server.opt-level=0 \
        --features trace7-server/native-push,trace7-server/native-metrics \
        --lib --bin trace7-server --test recovery; \
    "$@" -- --quiet; \
    export PGHOST=/build/game/.postgres PGPORT=55431 PGDATA=/run/replay-tests/data; \
    install -d -m 0700 -o postgres "$PGDATA" "$PGHOST"; \
    pg=/usr/lib/postgresql/15/bin; \
    runuser -u postgres -- "$pg/initdb" -D "$PGDATA" --no-sync --encoding=UTF8 --locale=C \
        --auth-local=trust --auth-host=reject; \
    runuser -u postgres -- "$pg/pg_ctl" -D "$PGDATA" -l "$PGDATA/server.log" \
        -o "-c listen_addresses= -p $PGPORT -k $PGHOST" -w start; \
    trap 'runuser -u postgres -- "$pg/pg_ctl" -D "$PGDATA" -m fast -w stop' EXIT; \
    "$pg/createuser" -U postgres nr_game; \
    "$pg/createdb" -U postgres --owner=nr_game netrunner; \
    log=/run/replay-tests/results; \
    "$@" -- --ignored --test-threads=1 --color=never --format=pretty --exact \
        native::matches::legacy::tests::links::sealed_links_preserve_guest_policy_and_only_the_published_seat \
        native::matches::legacy::tests::links::rotated_and_revoked_keys_cannot_be_resurrected_by_retries_or_the_original_document \
        native::matches::legacy::tests::links::an_archive_grant_cannot_outlive_its_branch_deadlines_or_native_replacement \
        native::schema::tests::initialize::online_transition_requires_the_marker_checksum_and_both_enabled_triggers \
        native::schema::tests::initialize::online_transition_keeps_guest_claims_and_heist_abandonment_in_sync \
        native::schema::tests::initialize::revoking_the_last_archive_link_preserves_the_original_and_survives_restart \
        > "$log" || { cat "$log"; exit 1; }; \
    cat "$log"; \
    test "$(grep -c '^test .* \.\.\. ok$' "$log")" = 6

FROM debian:bookworm-slim AS native-runtime
WORKDIR /srv/netrunner/game
RUN apt-get update && apt-get install -y --no-install-recommends libsqlite3-0 ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --link --from=native-compiler /export/trace7-server /export/trace7-init /usr/local/bin/
COPY --link game/data/languages/ ./data/languages/
COPY --link game/server/releaseNotes.json ./server/
COPY --link game/public/privacy.html game/public/join-alerts.js ./public/
COPY --link --from=redirects /export/media-redirects.sqlite /export/media-manifest.sha256 ./
# A new commit changes the version stamp even when every browser byte is unchanged.
COPY --link --exclude=manifest.json --from=browser /srv/netrunner/game/public/ ./public/
COPY --link --from=native-site /srv/netrunner/game/public/manifest.json ./public/
ARG GAME_RELEASE_NUMBER=0
ARG GAME_COMMIT_SHA
ENV TRACE7_MEDIA_MODE=r2 \
    GAME_RELEASE_NUMBER=${GAME_RELEASE_NUMBER} GAME_COMMIT_SHA=${GAME_COMMIT_SHA}
USER 1000:1000
RUN --network=none ! command -v node && ! command -v bun && test ! -e node_modules \
    && test -x /usr/local/bin/trace7-server && test -x /usr/local/bin/trace7-init \
    && test -s public/manifest.json && test -s public/pages/game.html && test -s public/packs/pages.js \
    && test -s media-redirects.sqlite && test -s server/releaseNotes.json
EXPOSE 4310
CMD ["/usr/local/bin/trace7-server"]

# CI starts this exact target with the same release metadata before publication.
FROM native-runtime AS runtime
