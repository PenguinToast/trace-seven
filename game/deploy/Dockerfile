# syntax=docker/dockerfile:1
FROM node:22-bookworm-slim AS base
WORKDIR /srv/netrunner/game

FROM base AS dependencies
COPY --link game/package.json game/package-lock.json ./
RUN --mount=type=cache,id=netrunner-npm,target=/root/.npm \
    npm ci --ignore-scripts --no-audit --no-fund

FROM dependencies AS shared
# Keep the browser shell and translations out of the simulations. The
# packaging check follows imports at each RUN and rejects missing sources.
COPY --link --exclude=public --exclude=data/faceArchive --exclude=deploy --exclude=server --exclude=rust \
    --exclude=**/*.tsx --exclude=**/*.css --exclude=index.html --exclude=build.mjs --exclude=data/languages \
    --exclude=tests/**/*.test.ts --exclude=tests/audit/logGames.ts --exclude=tests/audit/decisionPanel.ts \
    --exclude=tests/checkProgressSchema.mjs --exclude=tests/checkEffects.mjs \
    --exclude=tests/checkDecisionPanel.ts --exclude=tests/checkLanguages.ts --exclude=tests/checkNativeViews.ts \
    --exclude=tests/recovery --exclude=tests/server --exclude=tests/media --exclude=tests/ui game/ ./

FROM shared AS gameplay
COPY --link --exclude=recovery --exclude=server --exclude=media --exclude=ui --exclude=heist/systemNames.test.ts --exclude=audit/logGames.ts \
    --exclude=audit/decisionPanel.ts --exclude=checkProgressSchema.mjs --exclude=checkEffects.mjs \
    --exclude=checkDecisionPanel.ts --exclude=checkLanguages.ts --exclude=checkNativeViews.ts game/tests/ ./tests/
# The catalog suite verifies the original art file for every printed face.
RUN --network=none --mount=type=bind,source=library/art/objects,target=/srv/netrunner/library/art/objects \
    node --experimental-strip-types rulingChecks.mjs

FROM shared AS source
COPY --link game/*.tsx game/index.html game/build.mjs ./
COPY --link --exclude=**/*.ts --exclude=**/*.json game/ui/ ./ui/
COPY --link game/data/languages/ ./data/languages/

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

# Each concurrent Bake target must request the same filtered context.
# A root bind unifies their source paths without copying media into layers.
FROM base AS media-input-check
RUN --network=none --mount=type=bind,source=.,target=/inputs \
    test -s /inputs/game/data/faceArchive/index.json && \
    test -d /inputs/game/public/translations && \
    test -d /inputs/library/art/objects && \
    touch -d @0 /tmp/media-inputs-ok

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

# Keep the broad preflight outside the decoder and verified export keys.
COPY --link --from=media-input-check /tmp/media-inputs-ok /tmp/media-inputs-ok

# Generate the small origin lookup from exactly the manifest sent to CI.
FROM media AS redirects
COPY --link game/deploy/build-redirects.mjs ./deploy/
RUN --network=none node --experimental-strip-types deploy/build-redirects.mjs /export

# These checks and the browser build can run in parallel. Editing a server
# route does not invalidate the browser bundle or its in-process rules tests.
FROM shared AS log-audit
COPY --link game/tests/audit/logGames.ts ./tests/audit/
# Reserve four of the six build cores for the concurrent Node rules suite.
RUN --network=none TRACE7_AUDIT_WORKERS=2 npm run audit:log && touch /tmp/log-verified

FROM source AS checked
COPY --link game/server/ ./server/
COPY --link game/tests/ ./tests/
# Check the same stage inputs locally and in CI without invalidating the
# media export or browser build when the packaging check changes.
COPY --link game/deploy/ ./deploy/
COPY --link game/rust/database/sql/ ./rust/database/sql/
COPY --link game/rust/asset-config.ts ./rust/
COPY --link game/rust/assets/browser.json ./rust/assets/
# The voice check reads the recorded clips. Other static files are runtime inputs.
RUN --mount=from=log-audit,source=/tmp/log-verified,target=/tmp/log-verified \
    --mount=type=bind,source=game/public/voice,target=/srv/netrunner/game/public/voice \
    test -f /tmp/log-verified && npm run check && node --test deploy/test-stage-media.mjs

FROM catalog AS browser
COPY --link game/server/releaseNotes.json ./server/
COPY --link --exclude=recovery --exclude=server --exclude=media --exclude=audit/logGames.ts \
    --exclude=audit/decisionPanel.ts --exclude=checkProgressSchema.mjs --exclude=checkEffects.mjs \
    --exclude=checkDecisionPanel.ts --exclude=checkLanguages.ts --exclude=checkNativeViews.ts game/tests/ ./tests/
COPY --link game/rust/asset-config.ts ./rust/
COPY --link game/rust/assets/browser.json ./rust/assets/
COPY --link --from=media /export/media-manifest.json /tmp/trace7-media-manifest.json
COPY --link game/public/trace-seven.webmanifest ./public/
COPY --link library/raw/netrunnerdb-cards.json library/raw/netrunnerdb-rulings.json ../library/raw/
COPY --link reference/rulings-index.json ../reference/
# Only the matching test stage supplies executed assertions and message keys.
RUN --mount=from=gameplay,source=/srv/netrunner/game/.gameplay/verified.json,target=/srv/netrunner/game/.gameplay/verified.json \
    --mount=type=bind,source=library/art/objects,target=/srv/netrunner/library/art/objects \
    TRACE7_STAGED_MEDIA=/tmp/trace7-media-manifest.json npm run build

# Exercise the generated browser and packed asset policies independently of
# the release process. This also requires every source check above to pass.
FROM checked AS browser-tests
COPY --link --from=media /export/media-manifest.json ./
COPY --link --from=browser /srv/netrunner/game/public/ ./public/
COPY --link game/public/privacy.html game/public/join-alerts.js ./public/
RUN --network=none --mount=from=decoder,source=/srv/netrunner/game/deploy,target=/sources/game/deploy \
    --mount=from=decoder,source=/srv/netrunner/game/server,target=/sources/game/server \
    --mount=type=bind,source=game/public,target=/sources/game/public \
    --mount=type=bind,source=game/data/faceArchive,target=/sources/game/data/faceArchive \
    --mount=type=bind,source=library/art/objects,target=/sources/library/art/objects \
    --mount=type=tmpfs,target=/srv/netrunner/game/media-objects \
    TRACE7_PACKED_SOURCE=/sources/game TRACE7_MEDIA_MODE=packed \
    node --experimental-strip-types --test ./tests/media/*.test.ts

# A separate Node client exercises the published Rust image over the wire.
FROM dependencies AS native-client
COPY --link --from=media /export/media-manifest.json ./
COPY --link game/deploy/check-native.mjs ./deploy/
COPY --link game/data/decks.json ./data/
USER 1000:1000

# Buildx supplies this context only for deployments. Inventory changes must
# not invalidate the media stage, the offline tests or the production image.
FROM scratch AS media-inventory
FROM python:3.12-slim-bookworm@sha256:44cf1793efa7c7a476bb0f2cff81443f4a072c90c1cb127e2924933daa3e8c64 AS handoff
WORKDIR /srv/netrunner/game
COPY --link --from=decoder /srv/netrunner/game/server/ ./server/
COPY --link game/deploy/stream-media.mjs game/deploy/stage-media.mjs ./deploy/
COPY --link game/deploy/media_handoff.py game/deploy/media_limits.py game/deploy/bundle_image.py game/deploy/browser_files.py game/deploy/check_public_assets.py ./deploy/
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

FROM rust:1.100.1-bookworm@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d AS native-compiler
WORKDIR /srv/netrunner/game
RUN apt-get update && apt-get install -y --no-install-recommends libsqlite3-dev pkg-config rsync postgresql-15 python3 curl \
    && rm -rf /var/lib/apt/lists/*
# Match mise's compiler and install both tools from the locked Linux archive.
ARG TARGETARCH
COPY --link game/deploy/ci_kache.py ./deploy/
RUN --mount=type=bind,source=mise.toml,target=/mise.toml \
    --mount=type=bind,source=mise.lock,target=/mise.lock \
    python3 -B deploy/ci_kache.py install "$TARGETARCH"
ENV KACHE_CONFIG=/srv/netrunner/game/rust/kache.toml
# The compiler consumes the reviewed browser allowlist and SQL directly.
COPY --link --exclude=asset-config.ts --exclude=archive/tests --exclude=live/tests game/rust/ ./rust/
COPY --link game/engine/cardPool2026.json ./engine/
COPY --link game/heist/corpLists.json game/heist/runners.json ./heist/
COPY --link game/puzzles/catalog.json game/puzzles/expansion.json ./puzzles/
COPY --link game/data/*.json ./data/
# Cargo checks file timestamps. Update the cached sources by content so a
# branch switch or an older archive can't reuse an out-of-date executable.
# Keep target/ outside the mirrored tree, including incremental release data.
# The compiler omits test sources and fixtures. Preserve their timestamps
# between builds so Cargo can reuse unchanged test binaries. The test stage
# mirrors the full tree without these filters, including edits and deletions.
# Let rustc split the large optimized server across four workers. Keep
# the separate multi-package test build at two concurrent harnesses.
ARG CARGO_BUILD_JOBS=4
RUN --mount=type=cache,id=trace7-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=trace7-native-${TARGETARCH},target=/build,sharing=locked \
    test -s "$KACHE_CONFIG" && \
    rsync --recursive --checksum --delete \
        --filter='protect /rust/archive/tests/***' --filter='protect /rust/live/tests/***' \
        --filter='protect /tests/***' ./ /build/game/ && \
    python3 -B deploy/ci_kache.py cargo build --manifest-path /build/game/rust/Cargo.toml --target-dir /build/target \
        --locked --release -p trace7-server -p trace7-database --bin trace7-server --bin trace7-init \
        --features trace7-server/native-push,trace7-server/native-metrics && \
    mkdir /export && \
    install -D -t /export/usr/local/bin /build/target/release/trace7-server /build/target/release/trace7-init && \
    find /export -exec touch -d @0 {} +

# Exercise the same feature set on every release, including the migration
# ledger and frozen replay corpus. Limit the package overrides to tests.
# Keep archive decoding optimized for the frozen corpus. The packaged
# server and initializer use the original release profile above.
FROM native-compiler AS native-tests
COPY --link game/deploy/ci_native_tests.sh ./deploy/
COPY --link game/rust/archive/tests/ ./rust/archive/tests/
COPY --link game/rust/live/tests/recovery.rs ./rust/live/tests/
COPY --link game/rust/live/tests/recovery/ ./rust/live/tests/recovery/
COPY --link game/tests/recovery/positions.br game/tests/recovery/cases.json game/tests/recovery/coverage.json ./tests/recovery/
COPY --link game/tests/server/printIds.json ./tests/server/
COPY --link game/tests/engine/transcriptRows.json ./tests/engine/
COPY --link game/bench/historicalWorlds.json ./bench/
COPY --link --from=browser /srv/netrunner/game/public/index.html ./public/
COPY --link --from=media /export/media-manifest.json ./
# These PostgreSQL fixtures ignore DATABASE_URL and use only the checkout's
# private socket. The unoptimized async harness needs extra stack space for
# nested transactions such as a pace change during AI planning. Limit that
# setting to the test workers. Benchmarks and private corpus tools need
# separate inputs and are never part of the PostgreSQL fixtures.
# After compilation, the two suites can share the binaries. Keep the
# database environment private to its subshell and wait for both results.
# Capture both suites' views in a fresh image directory, outside the
# persistent Cargo cache and the temporary database mount.
RUN --mount=type=cache,id=trace7-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=trace7-native-${TARGETARCH},target=/build,sharing=locked \
    --mount=type=tmpfs,target=/run/replay-tests \
    set -eu; \
    rsync --recursive --checksum --delete ./ /build/game/; \
    set -- sh deploy/ci_native_tests.sh /build/game/rust/Cargo.toml /build/target; \
    export RUST_MIN_STACK=8388608; \
    start=$(date +%s); \
    python3 -B deploy/ci_kache.py "$@" --no-run; \
    compiled=$(date +%s); \
    echo "Rust test compilation took $((compiled - start))s"; \
    export TRACE7_WIRE_DIR=/tmp/trace7-wire; \
    mkdir -m 0700 "$TRACE7_WIRE_DIR"; \
    ( \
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
        "$@" -- native:: --ignored --test-threads=2 --color=never --format=pretty \
            --skip compare_library_decks --skip seeded::openings --skip checkpoint_policy_comparison \
            --skip independent_traces --skip expanded_archive_disclosures --skip audit_recordings \
            > "$log" || { cat "$log"; exit 1; }; \
        echo "Rust PostgreSQL fixtures and server tests took $(($(date +%s) - compiled))s"; \
        cat "$log"; \
        test "$(grep -c '^test native::.* \.\.\. ok$' "$log")" -ge 352; \
        for fixture in \
            native::matches::legacy::tests::links::sealed_links_preserve_guest_policy_and_only_the_published_seat \
            native::matches::legacy::tests::links::rotated_and_revoked_keys_cannot_be_resurrected_by_retries_or_the_original_document \
            native::matches::legacy::tests::links::an_archive_grant_cannot_outlive_its_branch_deadlines_or_native_replacement \
            native::account::tests::recordings::claimed_archive_keeps_its_signed_seat_and_read_only_report_source \
            native::matches::heist::tests::lifecycle::legacy_heist_abandonment_only_changes_progress_for_the_latest_owned_prep \
            native::matches::heist::tests::overdrive::a_security_four_hq_win_grants_the_retained_print_only_once \
            native::schema::tests::initialize::ledger_alone_cannot_admit_a_replica_missing_live_keys_or_summaries \
            native::schema::tests::initialize::incomplete_ledgers_and_old_recordings_never_trigger_a_conversion \
            native::schema::tests::initialize::simultaneous_initializers_install_once_and_recheck_with_writers \
            native::schema::tests::initialize::revoking_the_last_archive_link_preserves_the_original_and_survives_restart; do \
            grep -Fxq "test $fixture ... ok" "$log"; \
        done \
    ) & \
    database_pid=$!; \
    status=0; \
    "$@" -- --quiet --test-threads=3 || status=$?; \
    echo "Rust unit and recovery tests took $(($(date +%s) - compiled))s"; \
    wait "$database_pid" || status=$?; \
    echo "Combined Rust test execution took $(($(date +%s) - compiled))s"; \
    exit "$status"

# Check the exact output of the successful Rust suites against this
# browser's decoder. Neither the fixtures nor Node enter the runtime.
FROM checked AS native-views
RUN --network=none --mount=from=native-tests,source=/tmp/trace7-wire,target=/tmp/trace7-wire,ro \
    NODE_ENV=production node --experimental-strip-types tests/checkNativeViews.ts /tmp/trace7-wire

# Standalone builds supply an empty directory. Only the runtime consumes
# the optional named context, independently of the source and media trees.
FROM scratch AS opponent-bundle

FROM debian:bookworm-slim AS native-runtime
WORKDIR /srv/netrunner/game
RUN apt-get update && apt-get install -y --no-install-recommends libsqlite3-0 ca-certificates \
    && rm -rf /var/lib/apt/lists/*
# Both the expected digest and the mounted bytes key this layer. Reject
# unpinned inputs, links and extra files without printing their contents.
ARG TRACE7_OPPONENT_SHA256=""
RUN --network=none --mount=from=opponent-bundle,target=/run/trace7-opponent,ro \
    set -eu; \
    src=/run/trace7-opponent/opponent.so; \
    dest=/usr/local/lib/trace7/opponent.so; \
    test ! -e "$dest"; test ! -L "$dest"; \
    entries=$(find /run/trace7-opponent -mindepth 1 -maxdepth 1 -printf .); \
    if [ -z "${TRACE7_OPPONENT_SHA256:-}" ]; then \
        test -z "$entries"; \
    else \
        test "$entries" = .; test ! -L "$src"; test -f "$src"; test -s "$src"; \
        test "${#TRACE7_OPPONENT_SHA256}" = 64; \
        case "$TRACE7_OPPONENT_SHA256" in *[!0-9a-f]*) exit 1 ;; esac; \
        printf '%s  %s\n' "$TRACE7_OPPONENT_SHA256" "$src" | sha256sum --check --status -; \
        install -D -m 0444 "$src" "$dest"; \
        touch -d @0 /usr/local/lib/trace7 "$dest"; \
    fi
# Copy the complete, timestamp-normalized directory tree. Creating usr,
# local or bin here would give identical executables a new layer digest.
COPY --link --from=native-compiler /export/ /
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
