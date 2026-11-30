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

# Select only card images referenced by the shipped catalog. This layer is
# independent of game logic, so a normal code change reuses it at the registry.
FROM base AS art
COPY --link game/catalog.ts game/package.json ./
COPY --link game/heist/physical.ts game/heist/systems.ts game/heist/contacts.ts ./heist/
COPY --link game/data/cards.json game/data/cardArt.json game/data/decks.json game/data/banLists.json ./data/
COPY --link game/ui/cards/cardArt.ts ./ui/cards/
COPY --link game/deploy/stage-art.mjs ./deploy/
RUN --mount=type=bind,source=library/art/objects,target=/source \
    node --experimental-strip-types deploy/stage-art.mjs /source /art/objects

FROM dependencies AS source
COPY --link --exclude=public --exclude=deploy --exclude=server --exclude=server.ts \
    --exclude=tests/server game/ ./

# These checks and the browser build can run in parallel. Editing a server
# route does not invalidate the browser bundle or its in-process rules tests.
FROM source AS checked
COPY --link game/server.ts ./
COPY --link game/server/ ./server/
COPY --link game/tests/server/ ./tests/server/
# The voice check reads the recorded clips. Other static files are runtime inputs.
RUN --mount=type=bind,source=game/public/voice,target=/srv/netrunner/game/public/voice \
    npm run check

FROM source AS build
COPY --link --from=art /art/ ../library/art/
COPY --link library/raw/netrunnerdb-cards.json library/raw/netrunnerdb-rulings.json ../library/raw/
COPY --link reference/rulings-index.json ../reference/
RUN mkdir -p public && npm run build
# The build records ruling coverage via node:test. Exercise the same game
# logic with the serving runtime, isolating temporary card definitions.
RUN --mount=type=bind,from=bun,source=/usr/local/bin/bun,target=/usr/local/bin/bun \
    bun test --no-env-file --no-install --isolate tests/ai tests/engine tests/heist tests/rulings

FROM bun AS release
WORKDIR /srv/netrunner/game
# Start Bun directly. An obsolete Node command must not silently run Bun
# with Node flags via the upstream image's entrypoint or fallback symlink.
ENTRYPOINT []
RUN rm /usr/local/bun-node-fallback-bin/node
ENV NODE_ENV=production BUN_RUNTIME_TRANSPILER_CACHE_PATH=0
COPY --link --from=production-dependencies /srv/netrunner/game/node_modules ./node_modules/
RUN ! command -v node && test ! -e node_modules/ws
COPY --link --from=art /art/ ../library/art/
COPY --link library/rules/offline.html ../library/rules/
# Keep a static page edit from republishing fonts, artwork and recorded audio.
COPY --link game/public/voice/ ./public/voice/
COPY --link --exclude=voice --exclude=*.html game/public/ ./public/
COPY --link game/public/*.html ./public/
COPY --link game/data/ ./data/
COPY --link game/ai/ ./ai/
COPY --link --exclude=bench.ts game/heist/ ./heist/
COPY --link game/engine/ ./engine/
COPY --link game/puzzles/ ./puzzles/
COPY --link game/story/ ./story/
COPY --link --from=checked /srv/netrunner/game/server/ ./server/
COPY --link game/ui/cards/cardArt.ts ./ui/cards/
COPY --link game/package.json game/ai.ts game/catalog.ts game/engine.ts game/lists.ts \
    game/decisionLabels.ts game/matchSearch.ts game/searchText.ts game/logEvents.ts game/playSpeed.ts game/protocol.ts game/registry.ts game/server.ts game/types.ts game/version.ts ./
COPY --link --from=build /srv/netrunner/game/public/game.js /srv/netrunner/game/public/game.css \
    /srv/netrunner/game/public/index.html /srv/netrunner/game/public/manifest.json /srv/netrunner/game/public/rulings.json ./public/
ARG GAME_RELEASE_NUMBER=0
ARG GAME_COMMIT_SHA
ENV GAME_RELEASE_NUMBER=${GAME_RELEASE_NUMBER} GAME_COMMIT_SHA=${GAME_COMMIT_SHA}
USER 1000:1000
EXPOSE 4310
CMD ["bun", "--no-env-file", "--no-install", "server.ts"]

# Inherit the real launch command for the public-mode smoke test.
FROM release AS integration
COPY --link game/importSqlite.ts ./
COPY --link game/tests/server/ ./tests/server/
# The network test opens compressed replies with the browser's replay decoder.
COPY --link game/ui/table/replayFile.ts ./ui/table/
# Keep Node and npm ws private to the integration clients.
COPY --link --from=base /usr/local/bin/node ./tests/server/node
COPY --link --from=dependencies /srv/netrunner/game/node_modules/ws/ ./tests/server/node_modules/ws/

FROM release AS runtime
