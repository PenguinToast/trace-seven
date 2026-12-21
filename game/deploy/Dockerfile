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
COPY --link --exclude=public --exclude=data/faceArchive --exclude=deploy --exclude=server --exclude=server.ts \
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
# Reserve four of the six build cores for the concurrent Node rules suite.
RUN TRACE7_AUDIT_WORKERS=2 npm run audit:log
COPY --link game/server.ts ./
COPY --link game/server/ ./server/
COPY --link game/tests/server/ ./tests/server/
COPY --link game/tests/media/ ./tests/media/
COPY --link game/tests/recovery/ ./tests/recovery/
# Check the same stage inputs locally and in CI without invalidating the
# media export or browser build when the packaging check changes.
COPY --link game/deploy/ ./deploy/
# The voice check reads the recorded clips. Other static files are runtime inputs.
RUN --mount=type=bind,source=game/public/voice,target=/srv/netrunner/game/public/voice \
    npm run check && node --test deploy/test-stage-media.mjs

FROM catalog AS build
COPY --link --from=media /export/media-manifest.json /tmp/trace7-media-manifest.json
COPY --link game/public/trace-seven.webmanifest ./public/
COPY --link library/raw/netrunnerdb-cards.json library/raw/netrunnerdb-rulings.json ../library/raw/
COPY --link reference/rulings-index.json ../reference/
# The catalog test checks each printed face against the source archive. Both
# test runners need to see it, but no build or release layer needs to own it.
RUN --mount=type=bind,source=library/art/objects,target=/srv/netrunner/library/art/objects \
    TRACE7_STAGED_MEDIA=/tmp/trace7-media-manifest.json npm run build
# The build records ruling coverage via node:test. Exercise the same game
# logic with the serving runtime, isolating temporary card definitions.
RUN --mount=type=bind,from=bun,source=/usr/local/bin/bun,target=/usr/local/bin/bun \
    --mount=type=bind,source=library/art/objects,target=/srv/netrunner/library/art/objects \
    bun test --no-env-file --no-install --isolate tests/ai tests/engine tests/heist tests/rulings

FROM bun AS release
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
# The deployed server only uses published files. Keep the archive reader
# and offline card renderers out of both the release and packed tests.
COPY --link --exclude=systemArt.ts --exclude=archiveFaces.ts --exclude=historicalArt.ts --exclude=frameColor.ts --exclude=printDetails --exclude=rebootCorpFrame.ts --exclude=rebootRunnerFrame.ts --exclude=reprintEmblem.ts --exclude=*PrintFrame.ts --exclude=printFrame.ts --exclude=reprintFrame.ts --exclude=overdrive.ts --exclude=overdriveGlyphs.json --exclude=overdriveMotion \
    --from=checked /srv/netrunner/game/server/ ./server/
COPY --link game/ui/cards/cardArt.ts ./ui/cards/
COPY --link game/ui/i18n/messages.ts game/ui/i18n/lobby.ts ./ui/i18n/
# New shared modules belong in the runtime automatically. Leave out the
# browser catalog and standalone simulation and analysis tools.
COPY --link --exclude=browserPrintings.ts --exclude=fuzz.ts --exclude=league.ts \
    --exclude=metrics.ts --exclude=policyEval.ts --exclude=selfplay.ts game/package.json game/*.ts ./
COPY --link --from=build /srv/netrunner/game/public/game.js /srv/netrunner/game/public/game.css \
    /srv/netrunner/game/public/index.html /srv/netrunner/game/public/manifest.json /srv/netrunner/game/public/rulings.json \
    /srv/netrunner/game/public/site.webmanifest ./public/
COPY --link --from=build /srv/netrunner/game/public/pages/ ./public/pages/
COPY --link --from=build /srv/netrunner/game/public/packs/ ./public/packs/
ARG GAME_RELEASE_NUMBER=0
ARG GAME_COMMIT_SHA
ENV GAME_RELEASE_NUMBER=${GAME_RELEASE_NUMBER} GAME_COMMIT_SHA=${GAME_COMMIT_SHA}
# Stamp the packaged server after the cacheable browser build. Integration
# and production inherit the same manifest, even for unnumbered local images.
RUN bun --no-env-file --no-install -e 'import { version } from "./version.ts"; \
    const path = "public/manifest.json"; const manifest = await Bun.file(path).json(); \
    await Bun.write(path, JSON.stringify({ ...manifest, version }, null, 2))'
USER 1000:1000
EXPOSE 4310
CMD ["bun", "--no-env-file", "--no-install", "server.ts"]

# Inherit the real launch command for the public-mode smoke test.
FROM release AS integration-ci
# The production file handler must start without the offline manifest.
RUN --network=none test ! -e media-manifest.json && bun --no-env-file --no-install -e 'import "./server/files.ts"'
ENV TRACE7_MEDIA_MODE=packed
COPY --link --from=media /export/media-manifest.json ./media-manifest.json
# Server tests share fixtures and helpers with the rules and engine tests.
COPY --link game/tests/ ./tests/
COPY --link --from=base /usr/local/bin/node ./tests/server/node
# Both HTTP test clients have the complete catalog offline. They stage
# requested objects in RAM without shadowing the packaged server or bundles.
# Exercise recovery and trace export with the serving runtime and packaged
# dependencies. These tests need no database.
# A complete Heist history cold-loads and plays 167 prefixes in one test.
RUN --network=none --mount=type=bind,source=game,target=/sources/game \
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
COPY --link game/ui/practiceRules.ts ./ui/
# Keep npm ws private to the integration clients.
COPY --link --from=dependencies /srv/netrunner/game/node_modules/ws/ ./tests/server/node_modules/ws/

# Only the explicit offline target needs the expanded object tree.
FROM decoder AS offline-media
RUN --network=none --mount=from=catalog,source=/tmp/media-paths.json,target=/tmp/media-paths.json \
    --mount=type=bind,source=game/public,target=/srv/netrunner/game/public \
    --mount=type=bind,source=game/data/faceArchive,target=/srv/netrunner/game/data/faceArchive \
    --mount=type=bind,source=library/art/objects,target=/srv/netrunner/library/art/objects \
    node --experimental-strip-types deploy/stage-media.mjs /tmp/media-paths.json /export

FROM integration-ci AS integration
COPY --link --from=offline-media /export/index.json ./index.json
COPY --link --from=offline-media /export/objects/ ./media-objects/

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

FROM release AS runtime
