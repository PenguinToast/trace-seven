# syntax=docker/dockerfile:1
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
COPY --link game/data/cards.json game/data/cardArt.json game/data/decks.json game/data/banLists.json ./data/
COPY --link game/ui/cards/cardArt.ts ./ui/cards/
COPY --link game/deploy/stage-art.mjs ./deploy/
RUN --mount=type=bind,source=library/art/objects,target=/source \
    node --experimental-strip-types deploy/stage-art.mjs /source /art/objects

FROM dependencies AS source
COPY --link game/public/ ./public/
COPY --link --exclude=public --exclude=deploy --exclude=server --exclude=server.ts \
    --exclude=tests/server game/ ./

# These checks and the browser build can run in parallel. Editing a server
# route does not invalidate the browser bundle or its in-process rules tests.
FROM source AS checked
COPY --link game/server.ts ./
COPY --link game/server/ ./server/
COPY --link game/tests/server/ ./tests/server/
RUN npm run check

FROM source AS build
COPY --link --from=art /art/ ../library/art/
COPY --link library/raw/netrunnerdb-rulings.json ../library/raw/
COPY --link reference/rulings-index.json ../reference/
RUN npm run build

FROM base AS release
ENV NODE_ENV=production
COPY --link --from=production-dependencies /srv/netrunner/game/node_modules ./node_modules/
COPY --link --from=art /art/ ../library/art/
COPY --link library/rules/offline.html ../library/rules/
COPY --link game/public/ ./public/
COPY --link game/data/ ./data/
COPY --link game/ai/ ./ai/
COPY --link game/engine/ ./engine/
COPY --link game/puzzles/ ./puzzles/
COPY --link game/story/ ./story/
COPY --link --from=checked /srv/netrunner/game/server/ ./server/
COPY --link game/ui/cards/cardArt.ts ./ui/cards/
COPY --link game/package.json game/ai.ts game/catalog.ts game/engine.ts game/lists.ts \
    game/logEvents.ts game/protocol.ts game/registry.ts game/server.ts game/types.ts game/version.ts ./
COPY --link --from=build /srv/netrunner/game/public/game.js /srv/netrunner/game/public/game.css \
    /srv/netrunner/game/public/index.html /srv/netrunner/game/public/manifest.json /srv/netrunner/game/public/rulings.json ./public/
ARG GAME_RELEASE_NUMBER=0
ARG GAME_COMMIT_SHA
ENV GAME_RELEASE_NUMBER=${GAME_RELEASE_NUMBER} GAME_COMMIT_SHA=${GAME_COMMIT_SHA}
USER node
EXPOSE 4310
CMD ["node", "--experimental-strip-types", "server.ts"]

# The DB-backed suites run against exactly the packaged runtime and static assets.
FROM release AS integration
COPY --link game/importSqlite.ts ./
COPY --link game/tests/server/ ./tests/server/
CMD ["node", "--experimental-strip-types", "--test", "tests/server/*.test.ts"]

FROM release AS runtime
