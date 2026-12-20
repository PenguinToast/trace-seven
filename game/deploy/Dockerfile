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

# Build only from the catalog, voice script, artwork and generators. A server
# or ordinary UI change can reuse this complete export on the build runner.
FROM dependencies AS media
COPY --link game/package.json game/appearance.ts game/cardStyles.ts game/catalog.ts game/formatHistory.ts game/mediaUrl.ts game/outcomes.ts ./
COPY --link game/historicalPrints.ts game/reboot.ts ./
COPY --link game/data/rebootCards.json game/data/rebootPools.json game/data/localizedCatalog.ts game/data/rebootTranslations.ts ./data/
COPY --link game/data/rebootTranslations/ ./data/rebootTranslations/
COPY --link game/server/rebootPrintFrame.ts game/server/rebootScene.ts ./server/
COPY --link game/ui/i18n/formatFields.ts ./ui/i18n/
COPY --link game/data/historicalCards.json game/data/historicalRules.json game/data/setIndex.json ./data/
COPY --link game/data/historicalOverprints.json game/data/historicalCaptions.json game/data/historicalPaper.json game/data/historicalHD.json game/data/creditPath.json ./data/
COPY --link game/data/poolPrintings.json game/data/earlierRules.json game/data/copyCaptions.json game/data/reprintPaper.json game/data/reprintEmblems.json game/data/reprintSources.json game/data/printedTitles.json game/data/gameTitles.json game/data/translations.json ./data/
COPY --link game/ui/printedGlyphs.ts ./ui/
COPY --link game/ui/cards/printedEmphasis.ts game/ui/cards/names.ts ./ui/cards/
COPY --link library/raw/netrunnerdb-cards.json ../library/raw/
COPY --link game/data/languages/ ./data/languages/
COPY --link game/ui/i18n/messages.ts game/ui/i18n/common.ts game/ui/i18n/cards.ts game/ui/i18n/slots.ts ./ui/i18n/
COPY --link game/server/historicalArt.ts game/server/frameColor.ts game/server/reprintEmblem.ts game/server/printFrame.ts game/server/corpPrintFrame.ts game/server/runnerPrintFrame.ts game/server/reprintFrame.ts ./server/
COPY --link game/server/printDetails/ ./server/printDetails/
COPY --link game/data/cards.json game/data/cardArt.json game/data/compactPrints.json game/data/translatedArt.json game/data/decks.json game/data/banLists.json game/data/formatHistory.json ./data/
COPY --link game/story/ ./story/
COPY --link game/heist/ ./heist/
COPY --link game/engine/messages.ts game/engine/messageFormat.ts ./engine/
COPY --link game/ui/art/sources.ts ./ui/art/
COPY --link game/ui/cards/cardArt.ts ./ui/cards/
COPY --link game/server/overdriveMotion/ ./server/overdriveMotion/
COPY --link game/server/systemArt.ts game/server/overdrive.ts game/server/overdriveGlyphs.json \
    game/server/mediaManifest.ts ./server/
COPY --link game/deploy/stage-media.mjs game/deploy/media-paths.mjs game/deploy/grade-frames.mjs game/deploy/prepare-stock.mjs game/deploy/stock-zoom.mjs game/deploy/print-cache.mjs ./deploy/
RUN --mount=type=bind,source=game/public,target=/srv/netrunner/game/public \
    --mount=type=cache,id=netrunner-prints,target=/srv/netrunner/game/.print-cache,sharing=locked \
    --mount=type=bind,source=library/art/objects,target=/srv/netrunner/library/art/objects \
    node --experimental-strip-types deploy/stage-media.mjs /export

FROM dependencies AS source
COPY --link --exclude=public --exclude=deploy --exclude=server --exclude=server.ts \
    --exclude=tests/recovery --exclude=tests/server game/ ./

# These checks and the browser build can run in parallel. Editing a server
# route does not invalidate the browser bundle or its in-process rules tests.
FROM source AS checked
RUN npm run audit:log
COPY --link game/server.ts ./
COPY --link game/server/ ./server/
COPY --link game/tests/server/ ./tests/server/
COPY --link game/tests/recovery/ ./tests/recovery/
# Check the same stage inputs locally and in CI without invalidating the
# media export or browser build when the packaging check changes.
COPY --link game/deploy/ ./deploy/
# The voice check reads the recorded clips. Other static files are runtime inputs.
RUN --mount=type=bind,source=game/public/voice,target=/srv/netrunner/game/public/voice \
    npm run check

FROM source AS build
COPY --link --from=media /export/media-manifest.json /tmp/trace7-media-manifest.json
COPY --link game/server/mediaManifest.ts ./server/
COPY --link game/server/printDetails/stockZoom.ts ./server/printDetails/
COPY --link game/public/trace-seven.webmanifest ./public/
COPY --link game/deploy/media-paths.mjs ./deploy/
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
COPY --link --from=media /export/media-manifest.json ./media-manifest.json
COPY --link game/data/ ./data/
COPY --link game/ai/ ./ai/
COPY --link --exclude=bench.ts game/heist/ ./heist/
COPY --link game/engine/ ./engine/
COPY --link game/puzzles/ ./puzzles/
COPY --link game/story/ ./story/
# The checkout builds Heist faces from source paintings. Neither its
# renderer nor its inputs are needed by the release or packed tests.
COPY --link --exclude=systemArt.ts --exclude=historicalArt.ts --exclude=frameColor.ts --exclude=printDetails --exclude=rebootScene.ts --exclude=reprintEmblem.ts --exclude=*PrintFrame.ts --exclude=printFrame.ts --exclude=reprintFrame.ts --exclude=overdrive.ts --exclude=overdriveGlyphs.json --exclude=overdriveMotion \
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
FROM release AS server-tests
ENV TRACE7_MEDIA_MODE=packed
# Server tests share fixtures and helpers with the rules and engine tests.
COPY --link game/tests/ ./tests/
# Exercise recovery and trace export with the serving runtime and packaged
# dependencies. These tests need no database.
# A complete Heist history cold-loads and plays 167 prefixes in one test.
RUN --network=none --mount=from=media,source=/export/objects,target=/srv/netrunner/game/media-objects \
    bun test --no-env-file --no-install --isolate --timeout 30000 ./tests/server/position.test.ts \
    ./tests/server/priorOutcomes.test.ts ./tests/server/printedRules.test.ts \
    ./tests/server/fundingRecovery.test.ts ./tests/server/decisionOrder.test.ts \
    ./tests/server/obligations.test.ts ./tests/server/continuations.test.ts ./tests/server/frozenPositions.test.ts \
    ./tests/server/tracing.test.ts ./tests/server/files.test.ts
# Integration clients decode recordings and compute the browser's scorecard.
COPY --link game/ui/table/replayFile.ts game/ui/table/importReplay.ts game/ui/table/matchStats.ts ./ui/table/
# Start Skirmish with the same preset selection as the browser.
COPY --link game/ui/practiceRules.ts ./ui/
# Keep Node and npm ws private to the integration clients.
COPY --link --from=base /usr/local/bin/node ./tests/server/node
COPY --link --from=dependencies /srv/netrunner/game/node_modules/ws/ ./tests/server/node_modules/ws/

# Retain a fully playable offline image for explicit local builds.
FROM server-tests AS integration
COPY --link --from=media /export/index.json ./index.json
COPY --link --from=media /export/objects/ ./media-objects/

# Run against the complete immutable export. Collect the actual files exercised
# for the unchanged Node/Bun suites on the disposable PostgreSQL network.
FROM server-tests AS fixtures
RUN --network=none --mount=from=media,source=/export/objects,target=/srv/netrunner/game/media-objects \
    TRACE7_COLLECT_MEDIA=/tmp/test-objects ./tests/server/node --experimental-strip-types --test tests/server/files.test.ts

FROM server-tests AS integration-ci
COPY --link --from=fixtures /tmp/test-objects/ ./media-objects/

# Buildx supplies this context only for deployments. Inventory changes must
# not invalidate the media stage, the offline tests or the production image.
FROM scratch AS media-inventory
FROM python:3.12-slim-bookworm@sha256:44cf1793efa7c7a476bb0f2cff81443f4a072c90c1cb127e2924933daa3e8c64 AS handoff
WORKDIR /srv/netrunner/game
COPY --link game/deploy/media_handoff.py game/deploy/media_limits.py game/deploy/bundle_image.py game/deploy/check_public_assets.py ./deploy/
RUN --network=none --mount=from=media,source=/export,target=/export \
    --mount=from=media-inventory,target=/inventory \
    python3 -B deploy/media_handoff.py /export /handoff /inventory

FROM integration-ci AS integration-deploy
COPY --link --from=handoff /handoff/ /handoff/

FROM release AS runtime
